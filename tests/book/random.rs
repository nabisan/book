use book::{Book, Change, Depth, Diff, Level, Msg, Replaced, Top};
use expect_test::expect;
use venue::{Px, Qty, Side};

use crate::common::{book, change, id, ts};

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

fn side(r: &mut Rng, s: Side, most: u64) -> Vec<Level> {
    let tick = Px::lit("0.05").raw();
    let mid = Px::lit("100").raw();
    let count = r.below(most + 1);
    let mut ticks: Vec<i64> = Vec::new();
    while (ticks.len() as u64) < count {
        let k = i64::try_from(r.below(20)).expect("small") + 1;
        let t = match s {
            Side::Buy => -k,
            Side::Sell => k,
        };
        if !ticks.contains(&t) {
            ticks.push(t);
        }
    }
    let orders = r.below(2) == 0;
    ticks
        .into_iter()
        .map(|t| Level {
            px: Px::from_raw(mid + t * tick),
            qty: Qty::from_int(i64::try_from(r.below(1000)).expect("small") + 1).expect("qty"),
            orders: orders.then(|| u32::try_from(r.below(9)).expect("small") + 1),
        })
        .collect()
}

fn visible(b: &Book) -> Vec<(Side, Level)> {
    let mut v: Vec<(Side, Level)> = [Side::Buy, Side::Sell]
        .into_iter()
        .flat_map(|s| b.levels(s).map(move |l| (s, l)))
        .collect();
    v.sort_by_key(|(s, l)| (*s, l.px));
    v
}

fn wanted(bids: &[Level], asks: &[Level]) -> Vec<(Side, Level)> {
    let mut v: Vec<(Side, Level)> = bids
        .iter()
        .map(|l| (Side::Buy, *l))
        .chain(asks.iter().map(|l| (Side::Sell, *l)))
        .collect();
    v.sort_by_key(|(s, l)| (*s, l.px));
    v
}

fn fnv(h: &mut u64, s: &str) {
    for b in s.bytes() {
        *h ^= u64::from(b);
        *h = h.wrapping_mul(0x100_0000_01b3);
    }
}

fn run(seed: u64, depth: Depth, cases: u32) -> (u32, u32, u32, u64) {
    let most = match depth {
        Depth::Full => 12,
        Depth::Top(n) => u64::from(n),
    };
    let mut rng = Rng(seed);
    let (mut deltas, mut same, mut windowed) = (0, 0, 0);
    let mut digest = 0xcbf2_9ce4_8422_2325_u64;
    for case in 0..cases {
        let (ab, aa) = (
            side(&mut rng, Side::Buy, most),
            side(&mut rng, Side::Sell, most),
        );
        let (bb, ba) = (
            side(&mut rng, Side::Buy, most),
            side(&mut rng, Side::Sell, most),
        );
        let mut live = book(depth);
        let mut diff = Diff::default();
        let first = live.replace(
            ts(1),
            Top {
                bids: &ab,
                asks: &aa,
            },
            &mut diff,
        );
        assert_eq!(first, Ok(Replaced::Snapshot(1)), "case {case}");
        assert_eq!(visible(&live), wanted(&ab, &aa), "case {case}: snapshot");
        let second = live.replace(
            ts(2),
            Top {
                bids: &bb,
                asks: &ba,
            },
            &mut diff,
        );
        assert_eq!(visible(&live), wanted(&bb, &ba), "case {case}: replace");
        let changes: Vec<Change> = diff.changes().to_vec();
        for c in &changes {
            fnv(&mut digest, &change(c));
        }
        match second {
            Ok(Replaced::Delta(2)) => deltas += 1,
            Ok(Replaced::Same) => {
                same += 1;
                assert_eq!(changes, Vec::<Change>::new());
            }
            other => panic!("case {case}: {other:?}"),
        }
        if changes
            .iter()
            .any(|c| matches!(c.action, book::Action::OutOfView | book::Action::Reveal))
        {
            windowed += 1;
        }
        let mut replay = book(depth);
        let snapshot = Msg::Snapshot {
            instrument: id(),
            seq: 1,
            ts: ts(1),
            bids: &ab,
            asks: &aa,
        };
        assert_eq!(replay.apply(&snapshot), Ok(()), "case {case}");
        if !changes.is_empty() {
            let delta = Msg::Delta {
                instrument: id(),
                seq: 2,
                ts: ts(2),
                changes: &changes,
            };
            assert_eq!(replay.apply(&delta), Ok(()), "case {case}: replayed delta");
        }
        assert_eq!(visible(&replay), visible(&live), "case {case}: replay");
        assert_eq!(replay.state(), live.state(), "case {case}: state");
        let again = live.replace(
            ts(3),
            Top {
                bids: &bb,
                asks: &ba,
            },
            &mut diff,
        );
        assert_eq!(again, Ok(Replaced::Same), "case {case}: same twice");
        assert_eq!(live.seq(), replay.seq(), "case {case}: seq");
    }
    (deltas, same, windowed, digest)
}

pub(crate) fn replace_then_replay() {
    for (name, depth) in [
        ("Full", Depth::Full),
        ("Top(5)", Depth::Top(5)),
        ("Top(1)", Depth::Top(1)),
    ] {
        let (deltas, same, windowed, h) = run(0x5eed_0001, depth, 20_000);
        let (_, _, _, h2) = run(0x5eed_0001, depth, 20_000);
        assert_eq!(h, h2, "deterministic");
        println!(
            "{name}: 20000 cases, {deltas} deltas, {same} same, {windowed} with out-of-view or reveal, change digest {h:016x}"
        );
    }
    expect!(
        r"
        Full: 20000 cases, 20000 deltas, 0 same, 0 with out-of-view or reveal, change digest ffd7c028e6373edd
        Top(5): 20000 cases, 19991 deltas, 9 same, 3087 with out-of-view or reveal, change digest 8ea466b5c30a4817
        Top(1): 20000 cases, 18710 deltas, 1290 same, 8455 with out-of-view or reveal, change digest 3abcc0234c35e1df
        "
    );
}
