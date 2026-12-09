use std::hint::black_box;
use std::time::Instant;

use book::{Action, Attrib, Book, Change, Depth, Diff, Level, Msg, Shrink, Spec, Top};
use time_ns::Time;
use venue::{InstrumentId, Px, Qty, Side, Symbol, Ts, VenueId};

fn report(name: &str, calls: u32, mut call: impl FnMut(u32)) {
    let start = Instant::now();
    for i in 0..calls {
        call(black_box(i));
    }
    let tenths = start.elapsed().as_nanos() * 10 / u128::from(calls);
    println!("{name:<32} {:>5}.{} ns/call", tenths / 10, tenths % 10);
}

fn level(px: &str, qty: i64, orders: u32) -> Level {
    Level {
        px: Px::lit(px),
        qty: Qty::from_int(qty).expect("qty"),
        orders: Some(orders),
    }
}

fn ts(i: u32) -> Ts {
    Ts::local(Time::from_unix_ns(1_800_000_000_000_000_000 + i64::from(i)))
}

const CALLS: u32 = 2_000_000;

fn main() {
    let id = InstrumentId {
        venue: VenueId(7),
        symbol: Symbol::new("SBIN").expect("symbol"),
    };
    let spec = Spec {
        tick: Px::lit("0.05"),
        depth: Depth::Top(5),
        span: 4096,
    };
    let asks = [
        level("100.10", 40, 2),
        level("100.15", 60, 3),
        level("100.20", 80, 4),
        level("100.25", 20, 1),
        level("100.30", 90, 5),
    ];
    let t1 = [
        level("100", 300, 3),
        level("99.95", 100, 1),
        level("99.90", 150, 2),
        level("99.85", 500, 4),
        level("99.80", 75, 1),
    ];
    let t2 = [
        level("100.05", 50, 1),
        level("100", 300, 3),
        level("99.95", 100, 1),
        level("99.90", 150, 2),
        level("99.85", 500, 4),
    ];
    replace(id, spec, &t1, &t2, &asks);
    apply(id, spec, &t1, &asks);
    attrib();
}

fn replace(id: InstrumentId, spec: Spec, t1: &[Level], t2: &[Level], asks: &[Level]) {
    let mut b = Book::new(id, spec).expect("spec");
    let mut d = Diff::default();
    b.replace(ts(0), Top { bids: t1, asks }, &mut d)
        .expect("warm");
    report("replace Top(5), 2 changes", CALLS, |i| {
        let bids = if i % 2 == 0 { t2 } else { t1 };
        let r = b.replace(ts(i), Top { bids, asks }, &mut d);
        black_box(r.expect("replace"));
    });
    report("replace Top(5), same", CALLS, |i| {
        let r = b.replace(ts(i), Top { bids: t1, asks }, &mut d);
        black_box(r.expect("replace"));
    });
}

fn apply(id: InstrumentId, spec: Spec, t1: &[Level], asks: &[Level]) {
    let mut full = Book::new(
        id,
        Spec {
            depth: Depth::Full,
            ..spec
        },
    )
    .expect("spec");
    let snap = Msg::Snapshot {
        instrument: id,
        seq: 1,
        ts: ts(0),
        bids: t1,
        asks,
    };
    full.apply(&snap).expect("snapshot");
    let mut seq = 1;
    report("apply Delta, 1 update", CALLS, |i| {
        seq += 1;
        let change = [Change {
            side: Side::Buy,
            px: Px::lit("100"),
            qty: Qty::from_int(100 + i64::from(i % 7)).expect("qty"),
            orders: Some(3),
            action: Action::Update,
        }];
        let m = Msg::Delta {
            instrument: id,
            seq,
            ts: ts(i),
            changes: &change,
        };
        black_box(full.apply(&m)).expect("delta");
    });
    report("ahead at the 4th bid", CALLS, |_| {
        black_box(full.ahead(Side::Buy, black_box(Px::lit("99.85"))));
    });
    report("best bid + best ask", CALLS, |_| {
        black_box((full.best(Side::Buy), full.best(Side::Sell)));
    });
}

fn attrib() {
    let shrinks = [
        Shrink {
            side: Side::Sell,
            px: Px::lit("101"),
            by: Qty::from_int(200).expect("qty"),
        },
        Shrink {
            side: Side::Sell,
            px: Px::lit("101.05"),
            by: Qty::from_int(50).expect("qty"),
        },
    ];
    let mut attrib = Attrib::default();
    let mut out = Vec::with_capacity(8);
    report("attrib, 2 shrinks", CALLS, |_| {
        let r = attrib.run(
            &shrinks,
            Qty::from_int(230).expect("qty"),
            Some(Px::lit("101.05")),
            &mut out,
        );
        black_box(r).expect("attrib");
    });
}
