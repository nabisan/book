use std::fmt;

use venue::{InstrumentId, Px, Qty, Side, Ts};

use crate::fault::Fault;
use crate::ladder::{Cell, Ladder};
use crate::msg::{Action, Change, Level, Msg, Reason, Top};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Depth {
    Full,
    Top(u16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spec {
    pub tick: Px,
    pub depth: Depth,
    pub span: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpecError {
    Tick,
    Span,
    Depth,
    Duplicate,
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            SpecError::Tick => "tick must be positive",
            SpecError::Span => "span must be at least 1",
            SpecError::Depth => "Top(0) has no levels",
            SpecError::Duplicate => "instrument already added",
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Empty,
    Live,
    Crossed { bid: Px, ask: Px },
    Stale(Fault),
    Cleared(Reason),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub messages: u64,
    pub snapshots: u64,
    pub deltas: u64,
    pub trades: u64,
    pub clears: u64,
    pub changes: u64,
    pub faults: u64,
    pub ignored: u64,
    pub crossed: u64,
    pub time_back: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shrink {
    pub side: Side,
    pub px: Px,
    pub by: Qty,
}

#[derive(Clone, Debug, Default)]
pub struct Diff {
    changes: Vec<Change>,
    shrinks: Vec<Shrink>,
    order: Vec<(i64, usize)>,
}

impl Diff {
    pub fn changes(&self) -> &[Change] {
        &self.changes
    }

    pub fn shrinks(&self) -> &[Shrink] {
        &self.shrinks
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Replaced {
    Same,
    Snapshot(u64),
    Delta(u64),
}

#[derive(Clone, Debug)]
pub struct Book {
    instrument: InstrumentId,
    spec: Spec,
    bids: Ladder,
    asks: Ladder,
    seq: Option<u64>,
    ts: Option<Ts>,
    state: State,
    stats: Stats,
    undo: Vec<(Side, i64, Option<Cell>)>,
}

impl Book {
    pub fn new(instrument: InstrumentId, spec: Spec) -> Result<Book, SpecError> {
        if !spec.tick.is_positive() {
            return Err(SpecError::Tick);
        }
        if spec.span == 0 {
            return Err(SpecError::Span);
        }
        if spec.depth == Depth::Top(0) {
            return Err(SpecError::Depth);
        }
        let span = usize::try_from(spec.span).expect("u32 fits usize");
        Ok(Book {
            instrument,
            spec,
            bids: Ladder::new(Side::Buy, spec.tick, span),
            asks: Ladder::new(Side::Sell, spec.tick, span),
            seq: None,
            ts: None,
            state: State::Empty,
            stats: Stats::default(),
            undo: Vec::new(),
        })
    }

    pub fn instrument(&self) -> InstrumentId {
        self.instrument
    }

    pub fn spec(&self) -> Spec {
        self.spec
    }

    pub fn seq(&self) -> Option<u64> {
        self.seq
    }

    pub fn ts(&self) -> Option<Ts> {
        self.ts
    }

    pub fn state(&self) -> State {
        self.state
    }

    pub fn stats(&self) -> Stats {
        self.stats
    }

    pub fn is_usable(&self) -> bool {
        matches!(self.state, State::Live | State::Crossed { .. })
    }

    fn ladder(&self, side: Side) -> &Ladder {
        match side {
            Side::Buy => &self.bids,
            Side::Sell => &self.asks,
        }
    }

    fn ladder_mut(&mut self, side: Side) -> &mut Ladder {
        match side {
            Side::Buy => &mut self.bids,
            Side::Sell => &mut self.asks,
        }
    }

    pub fn best(&self, side: Side) -> Option<Level> {
        let l = self.ladder(side);
        let t = l.best()?;
        l.get(t).map(|c| l.level(t, c))
    }

    pub fn level(&self, side: Side, px: Px) -> Option<Level> {
        let l = self.ladder(side);
        let t = l.tick_of(px)?;
        l.get(t).map(|c| l.level(t, c))
    }

    pub fn levels(&self, side: Side) -> impl Iterator<Item = Level> + '_ {
        let l = self.ladder(side);
        l.levels().map(move |(t, c)| l.level(t, c))
    }

    pub fn len(&self, side: Side) -> usize {
        self.ladder(side).len()
    }

    pub fn spread(&self) -> Option<Px> {
        let bid = self.best(Side::Buy)?.px;
        let ask = self.best(Side::Sell)?.px;
        ask.checked_sub(bid)
    }

    pub fn mid(&self) -> Option<Px> {
        let bid = self.best(Side::Buy)?.px;
        let ask = self.best(Side::Sell)?.px;
        bid.checked_add(ask).map(|s| Px::from_raw(s.raw() / 2))
    }

    fn edge(&self, side: Side) -> Option<i64> {
        match self.spec.depth {
            Depth::Full => None,
            Depth::Top(n) => {
                let l = self.ladder(side);
                if l.len() >= usize::from(n) {
                    l.worst()
                } else {
                    None
                }
            }
        }
    }

    pub fn seen_to(&self, side: Side) -> Option<Px> {
        let l = self.ladder(side);
        self.edge(side).map(|t| l.px_of(t))
    }

    pub fn ahead(&self, side: Side, px: Px) -> Option<Qty> {
        let l = self.ladder(side);
        let t = l.tick_of(px)?;
        if self.edge(side).is_some_and(|e| l.better(e, t)) {
            return None;
        }
        let mut sum = Qty::ZERO;
        for (u, c) in l.levels() {
            if l.better(t, u) {
                break;
            }
            sum = sum.checked_add(c.qty)?;
        }
        Some(sum)
    }

    pub fn apply(&mut self, m: &Msg<'_>) -> Result<(), Fault> {
        self.stats.messages += 1;
        let r = self.apply_inner(m);
        match r {
            Ok(()) => {}
            Err(Fault::Stale { .. }) => self.stats.ignored += 1,
            Err(_) => self.stats.faults += 1,
        }
        r
    }

    fn apply_inner(&mut self, m: &Msg<'_>) -> Result<(), Fault> {
        if m.instrument() != self.instrument {
            return Err(Fault::Instrument);
        }
        let seq = m.seq();
        if let Some(last) = self.seq
            && seq <= last
        {
            return Err(Fault::Stale { last, got: seq });
        }
        match *m {
            Msg::Snapshot { ts, bids, asks, .. } => {
                self.snapshot(bids, asks).inspect_err(|f| {
                    self.bids.clear();
                    self.asks.clear();
                    self.state = State::Stale(*f);
                })?;
                self.stats.snapshots += 1;
                self.advance(seq, ts);
                self.settle();
                Ok(())
            }
            Msg::Delta { ts, changes, .. } => {
                self.continues(seq)?;
                self.delta(changes)
                    .inspect_err(|f| self.state = State::Stale(*f))?;
                self.stats.deltas += 1;
                self.stats.changes += changes.len() as u64;
                self.advance(seq, ts);
                self.settle();
                Ok(())
            }
            Msg::Trade { ts, px, qty, .. } => {
                self.continues(seq)?;
                if self.bids.tick_of(px).is_none() {
                    return Err(Fault::OffTick { px });
                }
                if !qty.is_positive() {
                    return Err(Fault::TradeQty);
                }
                self.stats.trades += 1;
                self.advance(seq, ts);
                Ok(())
            }
            Msg::Clear { ts, why, .. } => {
                self.bids.clear();
                self.asks.clear();
                self.stats.clears += 1;
                self.advance(seq, ts);
                self.state = State::Cleared(why);
                Ok(())
            }
        }
    }

    fn continues(&mut self, seq: u64) -> Result<(), Fault> {
        if !self.is_usable() {
            return Err(Fault::NoSnapshot);
        }
        let expected = self.seq.expect("usable has a seq") + 1;
        if seq != expected {
            let f = Fault::Gap { expected, got: seq };
            self.state = State::Stale(f);
            return Err(f);
        }
        Ok(())
    }

    fn advance(&mut self, seq: u64, ts: Ts) {
        if self.ts.is_some_and(|p| ts.recv < p.recv) {
            self.stats.time_back += 1;
        }
        self.seq = Some(seq);
        self.ts = Some(ts);
    }

    fn settle(&mut self) {
        let crossed = match (self.best(Side::Buy), self.best(Side::Sell)) {
            (Some(b), Some(a)) if b.px >= a.px => Some((b.px, a.px)),
            _ => None,
        };
        self.state = match crossed {
            Some((bid, ask)) => {
                if !matches!(self.state, State::Crossed { .. }) {
                    self.stats.crossed += 1;
                }
                State::Crossed { bid, ask }
            }
            None => State::Live,
        };
    }

    fn check(&self, side: Side, lv: &Level) -> Result<i64, Fault> {
        let t = self
            .ladder(side)
            .tick_of(lv.px)
            .ok_or(Fault::OffTick { px: lv.px })?;
        if !lv.qty.is_positive() {
            return Err(Fault::Qty { side, px: lv.px });
        }
        if lv.orders == Some(0) {
            return Err(Fault::Orders { side, px: lv.px });
        }
        Ok(t)
    }

    fn snapshot(&mut self, bids: &[Level], asks: &[Level]) -> Result<(), Fault> {
        self.bids.clear();
        self.asks.clear();
        for (side, levels) in [(Side::Buy, bids), (Side::Sell, asks)] {
            if let Depth::Top(n) = self.spec.depth
                && levels.len() > usize::from(n)
            {
                return Err(Fault::TooDeep {
                    side,
                    levels: levels.len(),
                });
            }
            for lv in levels {
                let t = self.check(side, lv)?;
                let l = self.ladder_mut(side);
                if l.get(t).is_some() {
                    return Err(Fault::Duplicate { side, px: lv.px });
                }
                if !l.fits(t) {
                    return Err(Fault::TooWide { side, px: lv.px });
                }
                l.set(
                    t,
                    Cell {
                        qty: lv.qty,
                        orders: lv.orders,
                    },
                );
            }
        }
        Ok(())
    }

    fn delta(&mut self, changes: &[Change]) -> Result<(), Fault> {
        self.undo.clear();
        let edges = [self.edge(Side::Buy), self.edge(Side::Sell)];
        let r = changes
            .iter()
            .try_for_each(|c| self.change(c, edges))
            .and_then(|()| self.window(changes));
        if r.is_err() {
            self.rollback();
        }
        r
    }

    fn change(&mut self, c: &Change, edges: [Option<i64>; 2]) -> Result<(), Fault> {
        let side = c.side;
        let edge = edges[usize::from(side == Side::Sell)];
        let windowed = matches!(self.spec.depth, Depth::Top(_));
        let t = match c.action {
            Action::New | Action::Update | Action::Reveal => self.check(side, &c.level())?,
            Action::Delete | Action::OutOfView => self
                .ladder(side)
                .tick_of(c.px)
                .ok_or(Fault::OffTick { px: c.px })?,
        };
        let l = self.ladder(side);
        let here = l.get(t);
        let beyond = edge.is_some_and(|e| l.better(e, t));
        let px = c.px;
        match c.action {
            Action::New if here.is_some() => return Err(Fault::Exists { side, px }),
            Action::New if beyond => return Err(Fault::Window { side, px }),
            Action::Reveal if !windowed || !beyond => return Err(Fault::Window { side, px }),
            Action::Reveal if here.is_some() => return Err(Fault::Exists { side, px }),
            Action::OutOfView if !windowed => return Err(Fault::Window { side, px }),
            Action::Update | Action::Delete | Action::OutOfView if here.is_none() => {
                return Err(Fault::Absent { side, px });
            }
            _ => {}
        }
        let prev = match c.action {
            Action::New | Action::Update | Action::Reveal => {
                if !l.fits(t) {
                    return Err(Fault::TooWide { side, px });
                }
                let cell = Cell {
                    qty: c.qty,
                    orders: c.orders,
                };
                self.ladder_mut(side).set(t, cell)
            }
            Action::Delete | Action::OutOfView => self.ladder_mut(side).remove(t),
        };
        self.undo.push((side, t, prev));
        Ok(())
    }

    fn window(&self, changes: &[Change]) -> Result<(), Fault> {
        let Depth::Top(n) = self.spec.depth else {
            return Ok(());
        };
        let n = usize::from(n);
        for side in [Side::Buy, Side::Sell] {
            let levels = self.ladder(side).len();
            if levels > n {
                return Err(Fault::TooDeep { side, levels });
            }
            if levels < n
                && let Some(c) = changes
                    .iter()
                    .find(|c| c.side == side && c.action == Action::OutOfView)
            {
                return Err(Fault::Window { side, px: c.px });
            }
        }
        Ok(())
    }

    fn rollback(&mut self) {
        while let Some((side, t, prev)) = self.undo.pop() {
            let l = self.ladder_mut(side);
            match prev {
                Some(c) => {
                    l.set(t, c);
                }
                None => {
                    l.remove(t);
                }
            }
        }
    }

    pub fn replace(&mut self, ts: Ts, top: Top<'_>, out: &mut Diff) -> Result<Replaced, Fault> {
        out.changes.clear();
        out.shrinks.clear();
        let seq = self.seq.map_or(1, |s| s + 1);
        let instrument = self.instrument;
        if !self.is_usable() {
            let m = Msg::Snapshot {
                instrument,
                seq,
                ts,
                bids: top.bids,
                asks: top.asks,
            };
            self.apply(&m)?;
            for side in [Side::Buy, Side::Sell] {
                let l = self.ladder(side);
                out.changes.extend(l.levels().map(|(t, c)| Change {
                    side,
                    px: l.px_of(t),
                    qty: c.qty,
                    orders: c.orders,
                    action: Action::New,
                }));
            }
            return Ok(Replaced::Snapshot(seq));
        }
        for (side, levels) in [(Side::Buy, top.bids), (Side::Sell, top.asks)] {
            self.diff_side(side, levels, out).inspect_err(|_| {
                self.stats.messages += 1;
                self.stats.faults += 1;
            })?;
        }
        if out.changes.is_empty() {
            return Ok(Replaced::Same);
        }
        let m = Msg::Delta {
            instrument,
            seq,
            ts,
            changes: &out.changes,
        };
        self.apply(&m)?;
        Ok(Replaced::Delta(seq))
    }

    fn diff_side(&self, side: Side, levels: &[Level], out: &mut Diff) -> Result<(), Fault> {
        if let Depth::Top(n) = self.spec.depth
            && levels.len() > usize::from(n)
        {
            return Err(Fault::TooDeep {
                side,
                levels: levels.len(),
            });
        }
        let l = self.ladder(side);
        out.order.clear();
        for (i, lv) in levels.iter().enumerate() {
            let t = self.check(side, lv)?;
            out.order.push((t, i));
        }
        match side {
            Side::Buy => out.order.sort_unstable_by_key(|p| std::cmp::Reverse(p.0)),
            Side::Sell => out.order.sort_unstable_by_key(|p| p.0),
        }
        if let Some(w) = out.order.windows(2).find(|w| w[0].0 == w[1].0) {
            return Err(Fault::Duplicate {
                side,
                px: levels[w[0].1].px,
            });
        }
        let full = matches!(self.spec.depth, Depth::Top(n) if levels.len() == usize::from(n));
        let new_edge = if full {
            out.order.last().map(|p| p.0)
        } else {
            None
        };
        let old_edge = self.edge(side);
        for (t, c) in l.levels() {
            let kept = match side {
                Side::Buy => out.order.binary_search_by(|p| t.cmp(&p.0)),
                Side::Sell => out.order.binary_search_by(|p| p.0.cmp(&t)),
            };
            if kept.is_ok() {
                continue;
            }
            let hidden = new_edge.is_some_and(|e| l.better(e, t));
            let action = if hidden {
                Action::OutOfView
            } else {
                Action::Delete
            };
            let px = l.px_of(t);
            out.changes.push(Change {
                side,
                px,
                qty: Qty::ZERO,
                orders: None,
                action,
            });
            if !hidden {
                out.shrinks.push(Shrink {
                    side,
                    px,
                    by: c.qty,
                });
            }
        }
        for &(t, i) in &out.order {
            let lv = levels[i];
            match l.get(t) {
                None => {
                    let revealed = old_edge.is_some_and(|e| l.better(e, t));
                    out.changes.push(Change {
                        side,
                        px: lv.px,
                        qty: lv.qty,
                        orders: lv.orders,
                        action: if revealed {
                            Action::Reveal
                        } else {
                            Action::New
                        },
                    });
                }
                Some(c) if c.qty != lv.qty || c.orders != lv.orders => {
                    out.changes.push(Change {
                        side,
                        px: lv.px,
                        qty: lv.qty,
                        orders: lv.orders,
                        action: Action::Update,
                    });
                    if lv.qty < c.qty {
                        out.shrinks.push(Shrink {
                            side,
                            px: lv.px,
                            by: c.qty - lv.qty,
                        });
                    }
                }
                Some(_) => {}
            }
        }
        Ok(())
    }
}
