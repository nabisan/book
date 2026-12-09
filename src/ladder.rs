use venue::{Px, Qty, Side};

use crate::msg::Level;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Cell {
    pub(crate) qty: Qty,
    pub(crate) orders: Option<u32>,
}

const EMPTY: Cell = Cell {
    qty: Qty::ZERO,
    orders: None,
};

const START: usize = 256;

#[derive(Clone, Debug)]
pub(crate) struct Ladder {
    side: Side,
    tick: i64,
    span: usize,
    base: i64,
    cells: Vec<Cell>,
    lo: i64,
    hi: i64,
    count: usize,
}

impl Ladder {
    pub(crate) fn new(side: Side, tick: Px, span: usize) -> Ladder {
        Ladder {
            side,
            tick: tick.raw(),
            span,
            base: 0,
            cells: vec![EMPTY; span.min(START)],
            lo: 0,
            hi: 0,
            count: 0,
        }
    }

    pub(crate) fn tick_of(&self, px: Px) -> Option<i64> {
        let r = px.raw();
        (r % self.tick == 0).then(|| r / self.tick)
    }

    pub(crate) fn px_of(&self, t: i64) -> Px {
        Px::from_raw(t * self.tick)
    }

    pub(crate) fn len(&self) -> usize {
        self.count
    }

    pub(crate) fn better(&self, a: i64, b: i64) -> bool {
        match self.side {
            Side::Buy => a > b,
            Side::Sell => a < b,
        }
    }

    pub(crate) fn get(&self, t: i64) -> Option<Cell> {
        if self.count == 0 || t < self.lo || t > self.hi {
            return None;
        }
        let c = self.cells[self.index(t)];
        (!c.qty.is_zero()).then_some(c)
    }

    pub(crate) fn best(&self) -> Option<i64> {
        (self.count > 0).then_some(match self.side {
            Side::Buy => self.hi,
            Side::Sell => self.lo,
        })
    }

    pub(crate) fn worst(&self) -> Option<i64> {
        (self.count > 0).then_some(match self.side {
            Side::Buy => self.lo,
            Side::Sell => self.hi,
        })
    }

    pub(crate) fn fits(&self, t: i64) -> bool {
        if self.count == 0 {
            return true;
        }
        let lo = self.lo.min(t);
        let hi = self.hi.max(t);
        hi.checked_sub(lo)
            .and_then(|w| usize::try_from(w).ok())
            .is_some_and(|w| w < self.span)
    }

    pub(crate) fn set(&mut self, t: i64, c: Cell) -> Option<Cell> {
        debug_assert!(!c.qty.is_zero());
        self.make_room(t);
        let i = self.index(t);
        let was = self.cells[i];
        self.cells[i] = c;
        if !was.qty.is_zero() {
            return Some(was);
        }
        if self.count == 0 {
            self.lo = t;
            self.hi = t;
        } else {
            self.lo = self.lo.min(t);
            self.hi = self.hi.max(t);
        }
        self.count += 1;
        None
    }

    pub(crate) fn remove(&mut self, t: i64) -> Option<Cell> {
        let was = self.get(t)?;
        let i = self.index(t);
        self.cells[i] = EMPTY;
        self.count -= 1;
        if self.count == 0 {
            return Some(was);
        }
        if t == self.lo {
            self.lo = self.next_up(t);
        }
        if t == self.hi {
            self.hi = self.next_down(t);
        }
        Some(was)
    }

    pub(crate) fn clear(&mut self) {
        if self.count > 0 {
            let (a, b) = (self.index(self.lo), self.index(self.hi));
            self.cells[a..=b].fill(EMPTY);
        }
        self.count = 0;
    }

    pub(crate) fn levels(&self) -> impl Iterator<Item = (i64, Cell)> + '_ {
        let n = if self.count == 0 {
            0
        } else {
            self.hi - self.lo + 1
        };
        (0..n).filter_map(move |k| {
            let t = match self.side {
                Side::Buy => self.hi - k,
                Side::Sell => self.lo + k,
            };
            let c = self.cells[self.index(t)];
            (!c.qty.is_zero()).then_some((t, c))
        })
    }

    pub(crate) fn level(&self, t: i64, c: Cell) -> Level {
        Level {
            px: self.px_of(t),
            qty: c.qty,
            orders: c.orders,
        }
    }

    fn index(&self, t: i64) -> usize {
        usize::try_from(t - self.base).expect("tick inside the ladder")
    }

    fn next_up(&self, from: i64) -> i64 {
        let mut t = from + 1;
        while self.cells[self.index(t)].qty.is_zero() {
            t += 1;
        }
        t
    }

    fn next_down(&self, from: i64) -> i64 {
        let mut t = from - 1;
        while self.cells[self.index(t)].qty.is_zero() {
            t -= 1;
        }
        t
    }

    fn inside(&self, t: i64) -> bool {
        t >= self.base && usize::try_from(t - self.base).is_ok_and(|i| i < self.cells.len())
    }

    fn make_room(&mut self, t: i64) {
        if self.inside(t) {
            return;
        }
        if self.count == 0 {
            self.base = Self::centre(t, 1, self.cells.len());
            return;
        }
        let (lo, hi) = (self.lo.min(t), self.hi.max(t));
        let need = usize::try_from(hi - lo + 1).expect("checked by fits");
        debug_assert!(need <= self.span);
        if need > self.cells.len() {
            let len = (need * 2).max(self.cells.len() * 2).min(self.span);
            let mut cells = vec![EMPTY; len];
            let base = Self::centre(lo, need, len);
            let from = self.index(self.lo)..=self.index(self.hi);
            let to = usize::try_from(self.lo - base).expect("inside");
            let n = from.end() - from.start() + 1;
            cells[to..to + n].copy_from_slice(&self.cells[from]);
            self.cells = cells;
            self.base = base;
            return;
        }
        let base = Self::centre(lo, need, self.cells.len());
        let start = self.index(self.lo);
        let n = self.index(self.hi) - start + 1;
        let to = usize::try_from(self.lo - base).expect("inside");
        self.cells.copy_within(start..start + n, to);
        let (head, rest) = self.cells.split_at_mut(to);
        head.fill(EMPTY);
        rest[n..].fill(EMPTY);
        self.base = base;
    }

    fn centre(lo: i64, need: usize, len: usize) -> i64 {
        let slack = i64::try_from((len - need) / 2).expect("small");
        lo - slack
    }
}
