use book::{Book, Depth, Diff, Level, Msg, Spec, Top};
use expect_test::expect;
use venue::{Px, Qty, Side};

use crate::common::{id, lv, n, px, result, show, spec, ts};

fn snap(b: &mut Book, seq: u64, bids: &[Level], asks: &[Level]) -> String {
    let at = ts(i64::try_from(seq).expect("small"));
    result(b.apply(&Msg::Snapshot {
        instrument: id(),
        seq,
        ts: at,
        bids,
        asks,
    }))
}

pub(crate) fn span_limit() {
    let mut b = Book::new(
        id(),
        Spec {
            span: 8,
            ..spec(Depth::Full)
        },
    )
    .expect("spec");
    println!(
        "8 ticks wide: {}",
        snap(
            &mut b,
            1,
            &[lv("100", "1", None), lv("99.65", "1", None)],
            &[]
        )
    );
    println!("{}", show(&b));
    println!(
        "9 ticks wide: {}",
        snap(
            &mut b,
            2,
            &[lv("100", "1", None), lv("99.60", "1", None)],
            &[]
        )
    );
    println!("{}", show(&b));
    println!(
        "sides are separate ladders: {}",
        snap(
            &mut b,
            3,
            &[lv("100", "1", None), lv("99.65", "1", None)],
            &[lv("100.05", "1", None), lv("100.40", "1", None)]
        )
    );
    println!("{}", show(&b));
    expect!(
        r"
        8 ticks wide: ok
          [live seq 1] asks: - bids: 100 1, 99.65 1
        9 ticks wide: fault: too wide buy 99.6
          [stale (too wide buy 99.6) seq 1] asks: - bids: -
        sides are separate ladders: ok
          [live seq 3] asks: 100.4 1, 100.05 1 bids: 100 1, 99.65 1
        "
    );
}

pub(crate) fn range_moves() {
    let mut b = Book::new(
        id(),
        Spec {
            span: 4096,
            ..spec(Depth::Top(3))
        },
    )
    .expect("spec");
    let mut d = Diff::default();
    let tick = px("0.05");
    let mut lines = Vec::new();
    let mut mid = px("100");
    for step in 0..2000_i64 {
        let drift = if (step / 500) % 2 == 0 { tick } else { -tick };
        mid = mid.checked_add(Px::from_raw(drift.raw() * 3)).expect("add");
        let at = |k: i64| Px::from_raw(mid.raw() + k * tick.raw());
        let bids = [
            Level {
                px: at(-1),
                qty: Qty::lit("10"),
                orders: Some(1),
            },
            Level {
                px: at(-2),
                qty: Qty::lit("20"),
                orders: Some(2),
            },
            Level {
                px: at(-3),
                qty: Qty::lit("30"),
                orders: Some(3),
            },
        ];
        let asks = [
            Level {
                px: at(1),
                qty: Qty::lit("11"),
                orders: Some(1),
            },
            Level {
                px: at(2),
                qty: Qty::lit("21"),
                orders: Some(2),
            },
            Level {
                px: at(3),
                qty: Qty::lit("31"),
                orders: Some(3),
            },
        ];
        let r = b.replace(
            ts(step),
            Top {
                bids: &bids,
                asks: &asks,
            },
            &mut d,
        );
        assert!(r.is_ok(), "step {step}: {r:?}");
        let got: Vec<Level> = b.levels(Side::Buy).chain(b.levels(Side::Sell)).collect();
        let want: Vec<Level> = bids.iter().chain(asks.iter()).copied().collect();
        assert_eq!(got.len(), 6, "step {step}");
        for w in &want {
            assert!(got.contains(w), "step {step}");
        }
        if step % 500 == 499 {
            lines.push(format!("step {step}: mid {}{}", n(mid), show(&b)));
        }
    }
    for l in lines {
        println!("{l}");
    }
    expect!(
        r"
        step 499: mid 175  [live seq 500] asks: 175.15 3/31, 175.1 2/21, 175.05 1/11 edge 175.15 bids: 174.95 1/10, 174.9 2/20, 174.85 3/30 edge 174.85
        step 999: mid 100  [live seq 1000] asks: 100.15 3/31, 100.1 2/21, 100.05 1/11 edge 100.15 bids: 99.95 1/10, 99.9 2/20, 99.85 3/30 edge 99.85
        step 1499: mid 175  [live seq 1500] asks: 175.15 3/31, 175.1 2/21, 175.05 1/11 edge 175.15 bids: 174.95 1/10, 174.9 2/20, 174.85 3/30 edge 174.85
        step 1999: mid 100  [live seq 2000] asks: 100.15 3/31, 100.1 2/21, 100.05 1/11 edge 100.15 bids: 99.95 1/10, 99.9 2/20, 99.85 3/30 edge 99.85
        "
    );
}

pub(crate) fn growth_and_negative() {
    let mut b = Book::new(
        id(),
        Spec {
            span: 4096,
            ..spec(Depth::Full)
        },
    )
    .expect("spec");
    let wide: Vec<Level> = (0..40)
        .map(|k| Level {
            px: Px::from_raw(px("100").raw() - k * 100 * px("0.05").raw()),
            qty: Qty::lit("1"),
            orders: None,
        })
        .collect();
    println!("40 levels over 3901 ticks: {}", snap(&mut b, 1, &wide, &[]));
    println!(
        "levels {} best {} worst {}",
        b.len(Side::Buy),
        n(b.best(Side::Buy).expect("best").px),
        n(b.levels(Side::Buy).last().expect("worst").px)
    );
    println!(
        "ahead at worst = {:?}",
        b.ahead(Side::Buy, b.levels(Side::Buy).last().expect("worst").px)
            .map(n)
    );
    let neg = [lv("-0.10", "5", None), lv("-0.25", "7", None)];
    let negask = [lv("0.05", "3", None), lv("-0.05", "2", None)];
    println!("negative prices: {}", snap(&mut b, 2, &neg, &negask));
    println!("{}", show(&b));
    println!("spread {:?} mid {:?}", b.spread().map(n), b.mid().map(n));
    let extreme = [
        Level {
            px: Px::from_raw(i64::MAX / 50_000_000 * 50_000_000),
            qty: Qty::lit("1"),
            orders: None,
        },
        Level {
            px: Px::from_raw(i64::MIN / 50_000_000 * 50_000_000),
            qty: Qty::lit("1"),
            orders: None,
        },
    ];
    println!(
        "extreme prices far apart: {}",
        snap(&mut b, 3, &extreme, &[])
    );
    println!("{}", show(&b));
    expect!(
        r#"
        40 levels over 3901 ticks: ok
        levels 40 best 100 worst -95
        ahead at worst = Some("40")
        negative prices: ok
          [live seq 2] asks: 0.05 3, -0.05 2 bids: -0.1 5, -0.25 7
        spread Some("0.05") mid Some("-0.075")
        extreme prices far apart: fault: too wide buy -9223372036.85
          [stale (too wide buy -9223372036.85) seq 2] asks: - bids: -
        "#
    );
}
