use std::fmt;

use venue::{InstrumentId, Px, Qty, Side, Ts};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Level {
    pub px: Px,
    pub qty: Qty,
    pub orders: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    New,
    Update,
    Delete,
    OutOfView,
    Reveal,
}

impl fmt::Display for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Action::New => "new",
            Action::Update => "update",
            Action::Delete => "delete",
            Action::OutOfView => "out-of-view",
            Action::Reveal => "reveal",
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Change {
    pub side: Side,
    pub px: Px,
    pub qty: Qty,
    pub orders: Option<u32>,
    pub action: Action,
}

impl Change {
    pub(crate) fn level(&self) -> Level {
        Level {
            px: self.px,
            qty: self.qty,
            orders: self.orders,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Reported,
    Inferred,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Gap,
    Session,
    Venue,
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Reason::Gap => "gap",
            Reason::Session => "session",
            Reason::Venue => "venue",
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Msg<'a> {
    Snapshot {
        instrument: InstrumentId,
        seq: u64,
        ts: Ts,
        bids: &'a [Level],
        asks: &'a [Level],
    },
    Delta {
        instrument: InstrumentId,
        seq: u64,
        ts: Ts,
        changes: &'a [Change],
    },
    Trade {
        instrument: InstrumentId,
        seq: u64,
        ts: Ts,
        px: Px,
        qty: Qty,
        aggressor: Option<Side>,
        source: Source,
    },
    Clear {
        instrument: InstrumentId,
        seq: u64,
        ts: Ts,
        why: Reason,
    },
}

impl Msg<'_> {
    pub fn instrument(&self) -> InstrumentId {
        match self {
            Msg::Snapshot { instrument, .. }
            | Msg::Delta { instrument, .. }
            | Msg::Trade { instrument, .. }
            | Msg::Clear { instrument, .. } => *instrument,
        }
    }

    pub fn seq(&self) -> u64 {
        match self {
            Msg::Snapshot { seq, .. }
            | Msg::Delta { seq, .. }
            | Msg::Trade { seq, .. }
            | Msg::Clear { seq, .. } => *seq,
        }
    }

    pub fn ts(&self) -> Ts {
        match self {
            Msg::Snapshot { ts, .. }
            | Msg::Delta { ts, .. }
            | Msg::Trade { ts, .. }
            | Msg::Clear { ts, .. } => *ts,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Top<'a> {
    pub bids: &'a [Level],
    pub asks: &'a [Level],
}
