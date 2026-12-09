use book::{Attrib, Book, Depth, Diff, Level, Top};
use expect_test::expect;
use venue::Qty;

use crate::common::{book, change, inferred, lv, px, q, ts};

fn case(
    name: &str,
    t1: (&[Level], &[Level]),
    t2: (&[Level], &[Level]),
    traded: &str,
    last: Option<&str>,
) {
    let mut b: Book = book(Depth::Top(5));
    let mut d = Diff::default();
    b.replace(
        ts(1),
        Top {
            bids: t1.0,
            asks: t1.1,
        },
        &mut d,
    )
    .expect("t1");
    b.replace(
        ts(2),
        Top {
            bids: t2.0,
            asks: t2.1,
        },
        &mut d,
    )
    .expect("t2");
    let mut out = Vec::new();
    let r = Attrib::default().run(d.shrinks(), q(traded), last.map(px), &mut out);
    println!("{name}: traded {traded} last {}", last.unwrap_or("-"));
    for c in d.changes() {
        println!("    change {}", change(c));
    }
    match r {
        Ok(()) => {
            for i in &out {
                println!("    {}", inferred(i));
            }
        }
        Err(f) => println!("    fault: {f}"),
    }
}

pub(crate) fn trades_vs_cancels() {
    let bid = [lv("100.95", "100", Some(1))];
    case(
        "diagram example",
        (
            &bid,
            &[lv("101", "200", Some(2)), lv("101.05", "300", Some(3))],
        ),
        (&bid, &[lv("101.05", "250", Some(3))]),
        "230",
        Some("101.05"),
    );
    case(
        "traded more than shrank: hidden",
        (&bid, &[lv("101", "200", Some(2))]),
        (&bid, &[lv("101", "150", Some(2))]),
        "80",
        Some("101"),
    );
    case(
        "no trade: all cancels",
        (&bid, &[lv("101", "200", Some(2))]),
        (&bid, &[lv("101", "150", Some(1))]),
        "0",
        Some("101"),
    );
    case(
        "no last price: cancels and hidden",
        (&bid, &[lv("101", "200", Some(2))]),
        (&bid, &[lv("101", "150", Some(2))]),
        "20",
        None,
    );
    case(
        "volume went down",
        (&bid, &[lv("101", "200", Some(2))]),
        (&bid, &[lv("101", "150", Some(2))]),
        "-5",
        Some("101"),
    );
    case(
        "both sides shrink, last at the bid: bid traded, ask cancelled",
        (
            &[lv("100.95", "100", Some(1)), lv("100.90", "40", Some(1))],
            &[lv("101", "200", Some(2))],
        ),
        (&[lv("100.90", "40", Some(1))], &[lv("101", "120", Some(2))]),
        "100",
        Some("100.95"),
    );
    expect!(
        r"
        diagram example: traded 230 last 101.05
            change delete sell 101
            change update sell 101.05 3/250
            trade 200 @ 101 (buy aggressor)
            trade 30 @ 101.05 (buy aggressor)
            cancel sell 20 @ 101.05
        traded more than shrank: hidden: traded 80 last 101
            change update sell 101 2/150
            trade 50 @ 101 (buy aggressor)
            hidden 30
        no trade: all cancels: traded 0 last 101
            change update sell 101 1/150
            cancel sell 50 @ 101
        no last price: cancels and hidden: traded 20 last -
            change update sell 101 2/150
            cancel sell 50 @ 101
            hidden 20
        volume went down: traded -5 last 101
            change update sell 101 2/150
            fault: volume went down
        both sides shrink, last at the bid: bid traded, ask cancelled: traded 100 last 100.95
            change delete buy 100.95
            change update sell 101 2/120
            trade 100 @ 100.95 (sell aggressor)
            cancel sell 80 @ 101
        "
    );
}

pub(crate) fn window_shrinks() {
    let bid = [lv("100.95", "100", Some(1))];
    let five_asks = [
        lv("101", "10", Some(1)),
        lv("101.05", "10", Some(1)),
        lv("101.10", "10", Some(1)),
        lv("101.15", "10", Some(1)),
        lv("101.20", "10", Some(1)),
    ];
    let pushed = [
        lv("100.95", "5", Some(1)),
        lv("101", "10", Some(1)),
        lv("101.05", "10", Some(1)),
        lv("101.10", "10", Some(1)),
        lv("101.15", "10", Some(1)),
    ];
    case(
        "out-of-view is not a cancel",
        (&bid, &five_asks),
        (&bid, &pushed),
        "0",
        Some("101"),
    );
    case(
        "reveal is not an add, the delete before it is",
        (&bid, &pushed),
        (&bid, &five_asks),
        "5",
        Some("100.95"),
    );
    let mut out = Vec::new();
    let r = Attrib::default().run(&[], Qty::ZERO, None, &mut out);
    println!(
        "nothing: {r:?} {}",
        out.iter().map(inferred).collect::<Vec<_>>().join(", ")
    );
    expect!(
        r"
        out-of-view is not a cancel: traded 0 last 101
            change out-of-view sell 101.2
            change new sell 100.95 1/5
        reveal is not an add, the delete before it is: traded 5 last 100.95
            change delete sell 100.95
            change reveal sell 101.2 1/10
            trade 5 @ 100.95 (buy aggressor)
        nothing: Ok(())
        "
    );
}
