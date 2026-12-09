use std::fmt;

use venue::{Px, Side};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    NoSnapshot,
    Instrument,
    Stale { last: u64, got: u64 },
    Gap { expected: u64, got: u64 },
    OffTick { px: Px },
    Qty { side: Side, px: Px },
    Orders { side: Side, px: Px },
    Duplicate { side: Side, px: Px },
    Absent { side: Side, px: Px },
    Exists { side: Side, px: Px },
    TooDeep { side: Side, levels: usize },
    TooWide { side: Side, px: Px },
    Window { side: Side, px: Px },
    TradeQty,
    Volume,
    Overflow,
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Fault::NoSnapshot => f.write_str("no snapshot"),
            Fault::Instrument => f.write_str("wrong instrument"),
            Fault::Stale { last, got } => write!(f, "stale seq {got}, last {last}"),
            Fault::Gap { expected, got } => write!(f, "gap: expected seq {expected}, got {got}"),
            Fault::OffTick { px } => write!(f, "off tick {px}"),
            Fault::Qty { side, px } => write!(f, "bad qty {side} {px}"),
            Fault::Orders { side, px } => write!(f, "bad order count {side} {px}"),
            Fault::Duplicate { side, px } => write!(f, "duplicate {side} {px}"),
            Fault::Absent { side, px } => write!(f, "absent {side} {px}"),
            Fault::Exists { side, px } => write!(f, "exists {side} {px}"),
            Fault::TooDeep { side, levels } => write!(f, "too deep {side} {levels} levels"),
            Fault::TooWide { side, px } => write!(f, "too wide {side} {px}"),
            Fault::Window { side, px } => write!(f, "window {side} {px}"),
            Fault::TradeQty => f.write_str("bad trade qty"),
            Fault::Volume => f.write_str("volume went down"),
            Fault::Overflow => f.write_str("overflow"),
        }
    }
}
