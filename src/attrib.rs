use venue::{Px, Qty, Side};

use crate::book::Shrink;
use crate::fault::Fault;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Inferred {
    Trade { px: Px, qty: Qty, aggressor: Side },
    Cancel { side: Side, px: Px, qty: Qty },
    Hidden { qty: Qty },
}

#[derive(Clone, Debug, Default)]
pub struct Attrib {
    order: Vec<(i64, u8, i64, usize)>,
}

fn other(side: Side) -> Side {
    match side {
        Side::Buy => Side::Sell,
        Side::Sell => Side::Buy,
    }
}

impl Attrib {
    pub fn run(
        &mut self,
        shrinks: &[Shrink],
        traded: Qty,
        last: Option<Px>,
        out: &mut Vec<Inferred>,
    ) -> Result<(), Fault> {
        out.clear();
        if traded.is_negative() {
            return Err(Fault::Volume);
        }
        self.order.clear();
        if let Some(last) = last {
            for (i, s) in shrinks.iter().enumerate() {
                let hit = match s.side {
                    Side::Sell => s.px <= last,
                    Side::Buy => s.px >= last,
                };
                if hit {
                    let away = (s.px.raw() - last.raw()).abs();
                    let rank = u8::from(s.side == Side::Buy);
                    let px = match s.side {
                        Side::Sell => s.px.raw(),
                        Side::Buy => -s.px.raw(),
                    };
                    self.order.push((-away, rank, px, i));
                }
            }
        }
        self.order.sort_unstable();
        let mut left = traded;
        for &(_, _, _, i) in &self.order {
            let s = shrinks[i];
            let take = s.by.min(left);
            left -= take;
            if take.is_positive() {
                out.push(Inferred::Trade {
                    px: s.px,
                    qty: take,
                    aggressor: other(s.side),
                });
            }
            let rest = s.by - take;
            if rest.is_positive() {
                out.push(Inferred::Cancel {
                    side: s.side,
                    px: s.px,
                    qty: rest,
                });
            }
        }
        for (i, s) in shrinks.iter().enumerate() {
            if self.order.iter().any(|o| o.3 == i) {
                continue;
            }
            out.push(Inferred::Cancel {
                side: s.side,
                px: s.px,
                qty: s.by,
            });
        }
        if left.is_positive() {
            out.push(Inferred::Hidden { qty: left });
        }
        Ok(())
    }
}
