use book::{Action, Book, Depth, Msg, Reason, Source, Spec, SpecError};
use expect_test::expect;
use venue::Side;

use crate::common::{book, ch, id, lv, other, px, q, result, show, spec, ts};

fn snap<'a>(seq: u64, bids: &'a [book::Level], asks: &'a [book::Level]) -> Msg<'a> {
    Msg::Snapshot {
        instrument: id(),
        seq,
        ts: ts(i64::try_from(seq).expect("small")),
        bids,
        asks,
    }
}

fn delta(seq: u64, changes: &[book::Change]) -> Msg<'_> {
    Msg::Delta {
        instrument: id(),
        seq,
        ts: ts(i64::try_from(seq).expect("small")),
        changes,
    }
}

fn step(b: &mut Book, name: &str, m: &Msg<'_>) {
    let r = b.apply(m);
    println!("{name}: {}", result(r));
    println!("{}", show(b));
}

pub(crate) fn specs() {
    for (name, s) in [
        (
            "tick 0",
            Spec {
                tick: px("0"),
                ..spec(Depth::Full)
            },
        ),
        (
            "tick negative",
            Spec {
                tick: px("-0.05"),
                ..spec(Depth::Full)
            },
        ),
        (
            "span 0",
            Spec {
                span: 0,
                ..spec(Depth::Full)
            },
        ),
        ("Top(0)", spec(Depth::Top(0))),
        ("ok", spec(Depth::Top(5))),
    ] {
        let r = Book::new(id(), s)
            .map(|_| ())
            .map_err(|e: SpecError| e.to_string());
        println!("{name}: {r:?}");
    }
    expect!(
        r#"
        tick 0: Err("tick must be positive")
        tick negative: Err("tick must be positive")
        span 0: Err("span must be at least 1")
        Top(0): Err("Top(0) has no levels")
        ok: Ok(())
        "#
    );
}

pub(crate) fn snapshots() {
    let mut b = book(Depth::Top(5));
    let bids = [lv("100", "300", Some(3)), lv("99.95", "100", Some(1))];
    let asks = [lv("100.10", "50", Some(2))];
    step(&mut b, "first", &snap(10, &bids, &asks));
    step(&mut b, "older snapshot", &snap(9, &bids, &[]));
    step(&mut b, "same seq", &snap(10, &bids, &[]));
    step(
        &mut b,
        "duplicate px",
        &snap(11, &[lv("100", "1", None), lv("100", "2", None)], &asks),
    );
    step(&mut b, "recover", &snap(12, &bids, &asks));
    step(
        &mut b,
        "off tick",
        &snap(13, &[lv("100.02", "1", None)], &[]),
    );
    step(&mut b, "qty 0", &snap(14, &[lv("100", "0", None)], &[]));
    step(
        &mut b,
        "qty negative",
        &snap(15, &[], &[lv("100.10", "-5", None)]),
    );
    step(
        &mut b,
        "orders 0 with qty",
        &snap(16, &[lv("100", "10", Some(0))], &[]),
    );
    let six = [
        lv("100", "1", None),
        lv("99.95", "1", None),
        lv("99.90", "1", None),
        lv("99.85", "1", None),
        lv("99.80", "1", None),
        lv("99.75", "1", None),
    ];
    step(&mut b, "six levels in Top(5)", &snap(17, &six, &[]));
    step(
        &mut b,
        "unsorted input",
        &snap(
            18,
            &[lv("99.90", "1", None), lv("100", "2", None)],
            &[lv("100.20", "3", None), lv("100.10", "4", None)],
        ),
    );
    step(&mut b, "one-sided", &snap(19, &[], &asks));
    step(&mut b, "empty both", &snap(20, &[], &[]));
    step(
        &mut b,
        "wrong instrument",
        &Msg::Snapshot {
            instrument: other(),
            seq: 21,
            ts: ts(21),
            bids: &bids,
            asks: &asks,
        },
    );
    println!("{:?}", b.stats());
    expect!(
        r"
        first: ok
          [live seq 10] asks: 100.1 2/50 bids: 100 3/300, 99.95 1/100
        older snapshot: fault: stale seq 9, last 10
          [live seq 10] asks: 100.1 2/50 bids: 100 3/300, 99.95 1/100
        same seq: fault: stale seq 10, last 10
          [live seq 10] asks: 100.1 2/50 bids: 100 3/300, 99.95 1/100
        duplicate px: fault: duplicate buy 100
          [stale (duplicate buy 100) seq 10] asks: - bids: -
        recover: ok
          [live seq 12] asks: 100.1 2/50 bids: 100 3/300, 99.95 1/100
        off tick: fault: off tick 100.02
          [stale (off tick 100.02) seq 12] asks: - bids: -
        qty 0: fault: bad qty buy 100
          [stale (bad qty buy 100) seq 12] asks: - bids: -
        qty negative: fault: bad qty sell 100.1
          [stale (bad qty sell 100.1) seq 12] asks: - bids: -
        orders 0 with qty: fault: bad order count buy 100
          [stale (bad order count buy 100) seq 12] asks: - bids: -
        six levels in Top(5): fault: too deep buy 6 levels
          [stale (too deep buy 6 levels) seq 12] asks: - bids: -
        unsorted input: ok
          [live seq 18] asks: 100.2 3, 100.1 4 bids: 100 2, 99.9 1
        one-sided: ok
          [live seq 19] asks: 100.1 2/50 bids: -
        empty both: ok
          [live seq 20] asks: - bids: -
        wrong instrument: fault: wrong instrument
          [live seq 20] asks: - bids: -
        Stats { messages: 14, snapshots: 5, deltas: 0, trades: 0, clears: 0, changes: 0, faults: 7, ignored: 2, crossed: 0, time_back: 0 }
        "
    );
}

pub(crate) fn deltas() {
    let mut b = book(Depth::Full);
    step(
        &mut b,
        "delta before snapshot",
        &delta(1, &[ch(Side::Buy, Action::New, "100", "1", None)]),
    );
    step(
        &mut b,
        "snapshot",
        &snap(
            1,
            &[lv("100", "300", Some(3))],
            &[lv("100.10", "50", Some(2))],
        ),
    );
    step(
        &mut b,
        "new + update",
        &delta(
            2,
            &[
                ch(Side::Buy, Action::New, "100.05", "50", Some(1)),
                ch(Side::Sell, Action::Update, "100.10", "80", Some(3)),
            ],
        ),
    );
    step(
        &mut b,
        "duplicate seq ignored",
        &delta(2, &[ch(Side::Buy, Action::Delete, "100.05", "0", None)]),
    );
    step(
        &mut b,
        "new on existing",
        &delta(3, &[ch(Side::Buy, Action::New, "100", "1", None)]),
    );
    println!("{:?}", b.stats());
    expect!(
        r"
        delta before snapshot: fault: no snapshot
          [empty seq -] asks: - bids: -
        snapshot: ok
          [live seq 1] asks: 100.1 2/50 bids: 100 3/300
        new + update: ok
          [live seq 2] asks: 100.1 3/80 bids: 100.05 1/50, 100 3/300
        duplicate seq ignored: fault: stale seq 2, last 2
          [live seq 2] asks: 100.1 3/80 bids: 100.05 1/50, 100 3/300
        new on existing: fault: exists buy 100
          [stale (exists buy 100) seq 2] asks: 100.1 3/80 bids: 100.05 1/50, 100 3/300
        Stats { messages: 5, snapshots: 1, deltas: 1, trades: 0, clears: 0, changes: 2, faults: 2, ignored: 1, crossed: 0, time_back: 0 }
        "
    );
}

fn recover(b: &mut Book, seq: u64) {
    let bids = [lv("100", "300", Some(3)), lv("100.05", "50", Some(1))];
    let asks = [lv("100.10", "80", Some(3))];
    step(b, "recover", &snap(seq, &bids, &asks));
}

pub(crate) fn delta_faults() {
    let mut b = book(Depth::Full);
    recover(&mut b, 4);
    step(
        &mut b,
        "update absent",
        &delta(5, &[ch(Side::Sell, Action::Update, "100.20", "1", None)]),
    );
    recover(&mut b, 6);
    step(
        &mut b,
        "delete absent",
        &delta(7, &[ch(Side::Buy, Action::Delete, "99.50", "0", None)]),
    );
    recover(&mut b, 8);
    step(
        &mut b,
        "fails at the third change: rolled back",
        &delta(
            9,
            &[
                ch(Side::Buy, Action::Delete, "100.05", "0", None),
                ch(Side::Sell, Action::New, "100.15", "10", Some(1)),
                ch(Side::Sell, Action::New, "100.10", "5", Some(1)),
            ],
        ),
    );
    recover(&mut b, 10);
    step(
        &mut b,
        "delete then new at one px",
        &delta(
            11,
            &[
                ch(Side::Buy, Action::Delete, "100.05", "0", None),
                ch(Side::Buy, Action::New, "100.05", "20", Some(1)),
            ],
        ),
    );
    step(
        &mut b,
        "gap",
        &delta(13, &[ch(Side::Buy, Action::Delete, "100.05", "0", None)]),
    );
    step(
        &mut b,
        "delta while stale",
        &delta(14, &[ch(Side::Buy, Action::Delete, "100.05", "0", None)]),
    );
    println!("{:?}", b.stats());
    expect!(
        r"
        recover: ok
          [live seq 4] asks: 100.1 3/80 bids: 100.05 1/50, 100 3/300
        update absent: fault: absent sell 100.2
          [stale (absent sell 100.2) seq 4] asks: 100.1 3/80 bids: 100.05 1/50, 100 3/300
        recover: ok
          [live seq 6] asks: 100.1 3/80 bids: 100.05 1/50, 100 3/300
        delete absent: fault: absent buy 99.5
          [stale (absent buy 99.5) seq 6] asks: 100.1 3/80 bids: 100.05 1/50, 100 3/300
        recover: ok
          [live seq 8] asks: 100.1 3/80 bids: 100.05 1/50, 100 3/300
        fails at the third change: rolled back: fault: exists sell 100.1
          [stale (exists sell 100.1) seq 8] asks: 100.1 3/80 bids: 100.05 1/50, 100 3/300
        recover: ok
          [live seq 10] asks: 100.1 3/80 bids: 100.05 1/50, 100 3/300
        delete then new at one px: ok
          [live seq 11] asks: 100.1 3/80 bids: 100.05 1/20, 100 3/300
        gap: fault: gap: expected seq 12, got 13
          [stale (gap: expected seq 12, got 13) seq 11] asks: 100.1 3/80 bids: 100.05 1/20, 100 3/300
        delta while stale: fault: no snapshot
          [stale (gap: expected seq 12, got 13) seq 11] asks: 100.1 3/80 bids: 100.05 1/20, 100 3/300
        Stats { messages: 10, snapshots: 4, deltas: 1, trades: 0, clears: 0, changes: 2, faults: 5, ignored: 0, crossed: 0, time_back: 0 }
        "
    );
}

pub(crate) fn crossed_and_window() {
    let mut b = book(Depth::Full);
    step(
        &mut b,
        "recover",
        &snap(
            15,
            &[lv("100", "300", Some(3))],
            &[lv("100.10", "80", Some(3))],
        ),
    );
    step(
        &mut b,
        "locked",
        &delta(16, &[ch(Side::Buy, Action::New, "100.10", "5", Some(1))]),
    );
    step(
        &mut b,
        "crossed further",
        &delta(17, &[ch(Side::Buy, Action::New, "100.15", "5", Some(1))]),
    );
    step(
        &mut b,
        "uncross",
        &delta(
            18,
            &[
                ch(Side::Buy, Action::Delete, "100.15", "0", None),
                ch(Side::Buy, Action::Delete, "100.10", "0", None),
            ],
        ),
    );
    step(
        &mut b,
        "off tick delete",
        &delta(19, &[ch(Side::Buy, Action::Delete, "100.01", "0", None)]),
    );
    step(
        &mut b,
        "recover",
        &snap(
            20,
            &[lv("100", "300", Some(3))],
            &[lv("100.10", "80", Some(3))],
        ),
    );
    step(
        &mut b,
        "OutOfView on Full",
        &delta(21, &[ch(Side::Buy, Action::OutOfView, "100", "0", None)]),
    );
    step(
        &mut b,
        "recover",
        &snap(
            22,
            &[lv("100", "300", Some(3))],
            &[lv("100.10", "80", Some(3))],
        ),
    );
    step(
        &mut b,
        "Reveal on Full",
        &delta(23, &[ch(Side::Buy, Action::Reveal, "99.95", "5", None)]),
    );
    println!("{:?}", b.stats());
    expect!(
        r"
        recover: ok
          [live seq 15] asks: 100.1 3/80 bids: 100 3/300
        locked: ok
          [crossed 100.1 >= 100.1 seq 16] asks: 100.1 3/80 bids: 100.1 1/5, 100 3/300
        crossed further: ok
          [crossed 100.15 >= 100.1 seq 17] asks: 100.1 3/80 bids: 100.15 1/5, 100.1 1/5, 100 3/300
        uncross: ok
          [live seq 18] asks: 100.1 3/80 bids: 100 3/300
        off tick delete: fault: off tick 100.01
          [stale (off tick 100.01) seq 18] asks: 100.1 3/80 bids: 100 3/300
        recover: ok
          [live seq 20] asks: 100.1 3/80 bids: 100 3/300
        OutOfView on Full: fault: window buy 100
          [stale (window buy 100) seq 20] asks: 100.1 3/80 bids: 100 3/300
        recover: ok
          [live seq 22] asks: 100.1 3/80 bids: 100 3/300
        Reveal on Full: fault: window buy 99.95
          [stale (window buy 99.95) seq 22] asks: 100.1 3/80 bids: 100 3/300
        Stats { messages: 9, snapshots: 3, deltas: 3, trades: 0, clears: 0, changes: 4, faults: 3, ignored: 0, crossed: 1, time_back: 0 }
        "
    );
}

pub(crate) fn trades_and_clears() {
    let mut b = book(Depth::Full);
    let trade = |seq: u64, p: &str, qty: &str| Msg::Trade {
        instrument: id(),
        seq,
        ts: ts(i64::try_from(seq).expect("small")),
        px: px(p),
        qty: q(qty),
        aggressor: Some(Side::Buy),
        source: Source::Reported,
    };
    step(&mut b, "trade before snapshot", &trade(1, "100", "5"));
    step(
        &mut b,
        "snapshot",
        &snap(1, &[lv("100", "300", None)], &[lv("100.10", "50", None)]),
    );
    step(&mut b, "trade", &trade(2, "100.10", "5"));
    step(&mut b, "trade off tick", &trade(3, "100.11", "5"));
    step(&mut b, "trade qty 0", &trade(3, "100.10", "0"));
    step(&mut b, "trade keeps seq", &trade(3, "100.10", "1"));
    step(
        &mut b,
        "clear",
        &Msg::Clear {
            instrument: id(),
            seq: 4,
            ts: ts(4),
            why: Reason::Session,
        },
    );
    step(
        &mut b,
        "delta after clear",
        &delta(5, &[ch(Side::Buy, Action::New, "100", "1", None)]),
    );
    step(&mut b, "trade after clear", &trade(5, "100", "1"));
    step(
        &mut b,
        "snapshot after clear",
        &snap(5, &[lv("100", "1", None)], &[]),
    );
    step(
        &mut b,
        "time goes back",
        &Msg::Snapshot {
            instrument: id(),
            seq: 6,
            ts: ts(1),
            bids: &[],
            asks: &[],
        },
    );
    println!("{:?}", b.stats());
    expect!(
        r"
        trade before snapshot: fault: no snapshot
          [empty seq -] asks: - bids: -
        snapshot: ok
          [live seq 1] asks: 100.1 50 bids: 100 300
        trade: ok
          [live seq 2] asks: 100.1 50 bids: 100 300
        trade off tick: fault: off tick 100.11
          [live seq 2] asks: 100.1 50 bids: 100 300
        trade qty 0: fault: bad trade qty
          [live seq 2] asks: 100.1 50 bids: 100 300
        trade keeps seq: ok
          [live seq 3] asks: 100.1 50 bids: 100 300
        clear: ok
          [cleared (session) seq 4] asks: - bids: -
        delta after clear: fault: no snapshot
          [cleared (session) seq 4] asks: - bids: -
        trade after clear: fault: no snapshot
          [cleared (session) seq 4] asks: - bids: -
        snapshot after clear: ok
          [live seq 5] asks: - bids: 100 1
        time goes back: ok
          [live seq 6] asks: - bids: -
        Stats { messages: 11, snapshots: 3, deltas: 0, trades: 2, clears: 1, changes: 0, faults: 5, ignored: 0, crossed: 0, time_back: 1 }
        "
    );
}
