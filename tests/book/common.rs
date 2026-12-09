use std::fmt::Write as _;

use book::{Action, Book, Change, Depth, Fault, Inferred, Level, Spec, State};
use time_ns::Time;
use venue::{InstrumentId, Px, Qty, Side, Symbol, Ts, VenueId};

pub(crate) fn id() -> InstrumentId {
    InstrumentId {
        venue: VenueId(7),
        symbol: Symbol::new("SBIN").expect("symbol"),
    }
}

pub(crate) fn other() -> InstrumentId {
    InstrumentId {
        venue: VenueId(7),
        symbol: Symbol::new("INFY").expect("symbol"),
    }
}

pub(crate) fn px(s: &str) -> Px {
    Px::lit(s)
}

pub(crate) fn q(s: &str) -> Qty {
    Qty::lit(s)
}

pub(crate) fn lv(p: &str, qty: &str, orders: Option<u32>) -> Level {
    Level {
        px: px(p),
        qty: q(qty),
        orders,
    }
}

pub(crate) fn ch(side: Side, action: Action, p: &str, qty: &str, orders: Option<u32>) -> Change {
    Change {
        side,
        px: px(p),
        qty: q(qty),
        orders,
        action,
    }
}

pub(crate) fn ts(ms: i64) -> Ts {
    Ts::local(Time::from_unix_ns(
        1_800_000_000_000_000_000 + ms * 1_000_000,
    ))
}

pub(crate) fn spec(depth: Depth) -> Spec {
    Spec {
        tick: px("0.05"),
        depth,
        span: 4096,
    }
}

pub(crate) fn book(depth: Depth) -> Book {
    Book::new(id(), spec(depth)).expect("spec")
}

pub(crate) fn n(x: impl std::fmt::Display) -> String {
    let s = x.to_string();
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        s
    }
}

pub(crate) fn level(l: &Level) -> String {
    match l.orders {
        Some(o) => format!("{} {}/{}", n(l.px), o, n(l.qty)),
        None => format!("{} {}", n(l.px), n(l.qty)),
    }
}

pub(crate) fn state(s: State) -> String {
    match s {
        State::Empty => "empty".to_owned(),
        State::Live => "live".to_owned(),
        State::Crossed { bid, ask } => format!("crossed {} >= {}", n(bid), n(ask)),
        State::Stale(f) => format!("stale ({})", fault(f)),
        State::Cleared(r) => format!("cleared ({r})"),
    }
}

pub(crate) fn fault(f: Fault) -> String {
    match f {
        Fault::OffTick { px } => format!("off tick {}", n(px)),
        Fault::Qty { side, px } => format!("bad qty {side} {}", n(px)),
        Fault::Orders { side, px } => format!("bad order count {side} {}", n(px)),
        Fault::Duplicate { side, px } => format!("duplicate {side} {}", n(px)),
        Fault::Absent { side, px } => format!("absent {side} {}", n(px)),
        Fault::Exists { side, px } => format!("exists {side} {}", n(px)),
        Fault::TooWide { side, px } => format!("too wide {side} {}", n(px)),
        Fault::Window { side, px } => format!("window {side} {}", n(px)),
        f => f.to_string(),
    }
}

pub(crate) fn result(r: Result<(), Fault>) -> String {
    match r {
        Ok(()) => "ok".to_owned(),
        Err(f) => format!("fault: {}", fault(f)),
    }
}

pub(crate) fn show(b: &Book) -> String {
    let mut s = String::new();
    let seq = b.seq().map_or("-".to_owned(), |x| x.to_string());
    write!(s, "  [{} seq {seq}]", state(b.state())).expect("String write");
    for side in [Side::Sell, Side::Buy] {
        let mut ls: Vec<String> = b.levels(side).map(|l| level(&l)).collect();
        if side == Side::Sell {
            ls.reverse();
        }
        let edge = b
            .seen_to(side)
            .map_or(String::new(), |p| format!(" edge {}", n(p)));
        write!(
            s,
            " {}: {}{edge}",
            if side == Side::Buy { "bids" } else { "asks" },
            if ls.is_empty() {
                "-".to_owned()
            } else {
                ls.join(", ")
            }
        )
        .expect("String write");
    }
    s
}

pub(crate) fn change(c: &Change) -> String {
    let what = match c.action {
        Action::Delete | Action::OutOfView => String::new(),
        _ => match c.orders {
            Some(o) => format!(" {o}/{}", n(c.qty)),
            None => format!(" {}", n(c.qty)),
        },
    };
    format!("{} {} {}{what}", c.action, c.side, n(c.px))
}

pub(crate) fn inferred(i: &Inferred) -> String {
    match i {
        Inferred::Trade { px, qty, aggressor } => {
            format!("trade {} @ {} ({aggressor} aggressor)", n(qty), n(px))
        }
        Inferred::Cancel { side, px, qty } => format!("cancel {side} {} @ {}", n(qty), n(px)),
        Inferred::Hidden { qty } => format!("hidden {}", n(qty)),
    }
}
