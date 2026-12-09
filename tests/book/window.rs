use book::{Action, Book, Depth, Diff, Level, Msg, Replaced, Top};
use expect_test::expect;
use venue::Side;

use crate::common::{book, ch, change, id, lv, n, px, result, show, ts};

fn replace(b: &mut Book, d: &mut Diff, name: &str, bids: &[Level], asks: &[Level]) {
    let at = ts(i64::try_from(b.seq().unwrap_or(0)).expect("small"));
    let r = b.replace(at, Top { bids, asks }, d);
    let what = match r {
        Ok(Replaced::Same) => "same".to_owned(),
        Ok(Replaced::Snapshot(s)) => format!("snapshot seq {s}"),
        Ok(Replaced::Delta(s)) => format!("delta seq {s}"),
        Err(f) => format!("fault: {}", crate::common::fault(f)),
    };
    println!("{name}: {what}");
    for c in d.changes() {
        println!("    {}", change(c));
    }
    println!("{}", show(b));
}

fn bids(levels: &[(&str, u32, &str)]) -> Vec<Level> {
    levels
        .iter()
        .map(|(p, o, qty)| lv(p, qty, Some(*o)))
        .collect()
}

pub(crate) fn depth_window() {
    let mut b = book(Depth::Top(5));
    let mut d = Diff::default();
    let asks = bids(&[("100.10", 2, "40")]);
    let t1 = bids(&[
        ("100", 3, "300"),
        ("99.95", 1, "100"),
        ("99.90", 2, "150"),
        ("99.85", 4, "500"),
        ("99.80", 1, "75"),
    ]);
    let t2 = bids(&[
        ("100.05", 1, "50"),
        ("100", 3, "300"),
        ("99.95", 1, "100"),
        ("99.90", 2, "150"),
        ("99.85", 4, "500"),
    ]);
    replace(&mut b, &mut d, "t1", &t1, &asks);
    replace(&mut b, &mut d, "t2: new best pushes 99.80 out", &t2, &asks);
    replace(&mut b, &mut d, "t3: 100.05 gone, 99.80 back", &t1, &asks);
    replace(&mut b, &mut d, "t3 again", &t1, &asks);
    let t4 = bids(&[
        ("100.10", 1, "5"),
        ("100.05", 1, "50"),
        ("100", 3, "300"),
        ("99.95", 1, "100"),
        ("99.90", 2, "150"),
    ]);
    replace(
        &mut b,
        &mut d,
        "two new bests push two out (crossing the ask)",
        &t4,
        &asks,
    );
    let thin = bids(&[("100", 3, "300"), ("99.95", 1, "100")]);
    replace(
        &mut b,
        &mut d,
        "side shrinks below 5: whole side visible, absent = delete",
        &thin,
        &[],
    );
    expect!(
        r"
        t1: snapshot seq 1
            new buy 100 3/300
            new buy 99.95 1/100
            new buy 99.9 2/150
            new buy 99.85 4/500
            new buy 99.8 1/75
            new sell 100.1 2/40
          [live seq 1] asks: 100.1 2/40 bids: 100 3/300, 99.95 1/100, 99.9 2/150, 99.85 4/500, 99.8 1/75 edge 99.8
        t2: new best pushes 99.80 out: delta seq 2
            out-of-view buy 99.8
            new buy 100.05 1/50
          [live seq 2] asks: 100.1 2/40 bids: 100.05 1/50, 100 3/300, 99.95 1/100, 99.9 2/150, 99.85 4/500 edge 99.85
        t3: 100.05 gone, 99.80 back: delta seq 3
            delete buy 100.05
            reveal buy 99.8 1/75
          [live seq 3] asks: 100.1 2/40 bids: 100 3/300, 99.95 1/100, 99.9 2/150, 99.85 4/500, 99.8 1/75 edge 99.8
        t3 again: same
          [live seq 3] asks: 100.1 2/40 bids: 100 3/300, 99.95 1/100, 99.9 2/150, 99.85 4/500, 99.8 1/75 edge 99.8
        two new bests push two out (crossing the ask): delta seq 4
            out-of-view buy 99.85
            out-of-view buy 99.8
            new buy 100.1 1/5
            new buy 100.05 1/50
          [crossed 100.1 >= 100.1 seq 4] asks: 100.1 2/40 bids: 100.1 1/5, 100.05 1/50, 100 3/300, 99.95 1/100, 99.9 2/150 edge 99.9
        side shrinks below 5: whole side visible, absent = delete: delta seq 5
            delete buy 100.1
            delete buy 100.05
            delete buy 99.9
            delete sell 100.1
          [live seq 5] asks: - bids: 100 3/300, 99.95 1/100
        "
    );
}

pub(crate) fn ahead_and_edges() {
    let mut b = book(Depth::Top(5));
    let mut d = Diff::default();
    let asks = bids(&[("100.10", 2, "40")]);
    let t1 = bids(&[
        ("100", 3, "300"),
        ("99.95", 1, "100"),
        ("99.90", 2, "150"),
        ("99.85", 4, "500"),
        ("99.80", 1, "75"),
    ]);
    let thin = bids(&[("100", 3, "300"), ("99.95", 1, "100")]);
    replace(&mut b, &mut d, "two bids, no asks", &thin, &[]);
    println!(
        "ahead bid 99.95 = {:?}",
        b.ahead(Side::Buy, px("99.95")).map(n)
    );
    println!(
        "ahead bid 99.00 = {:?}",
        b.ahead(Side::Buy, px("99")).map(n)
    );
    replace(&mut b, &mut d, "back to 5", &t1, &asks);
    println!(
        "ahead bid 99.80 (edge) = {:?}",
        b.ahead(Side::Buy, px("99.80")).map(n)
    );
    println!(
        "ahead bid 99.75 (beyond edge) = {:?}",
        b.ahead(Side::Buy, px("99.75")).map(n)
    );
    println!(
        "ahead bid 100.50 (better than best) = {:?}",
        b.ahead(Side::Buy, px("100.50")).map(n)
    );
    println!(
        "ahead bid 99.96 (off tick) = {:?}",
        b.ahead(Side::Buy, px("99.96")).map(n)
    );
    println!(
        "seen_to bid = {:?} ask = {:?}",
        b.seen_to(Side::Buy).map(n),
        b.seen_to(Side::Sell).map(n)
    );
    println!("spread {:?} mid {:?}", b.spread().map(n), b.mid().map(n));
    expect!(
        r#"
        two bids, no asks: snapshot seq 1
            new buy 100 3/300
            new buy 99.95 1/100
          [live seq 1] asks: - bids: 100 3/300, 99.95 1/100
        ahead bid 99.95 = Some("400")
        ahead bid 99.00 = Some("400")
        back to 5: delta seq 2
            new buy 99.9 2/150
            new buy 99.85 4/500
            new buy 99.8 1/75
            new sell 100.1 2/40
          [live seq 2] asks: 100.1 2/40 bids: 100 3/300, 99.95 1/100, 99.9 2/150, 99.85 4/500, 99.8 1/75 edge 99.8
        ahead bid 99.80 (edge) = Some("1125")
        ahead bid 99.75 (beyond edge) = None
        ahead bid 100.50 (better than best) = Some("0")
        ahead bid 99.96 (off tick) = None
        seen_to bid = Some("99.8") ask = None
        spread Some("0.1") mid Some("100.05")
        "#
    );
}

pub(crate) fn window_faults() {
    let five = bids(&[
        ("100", 3, "300"),
        ("99.95", 1, "100"),
        ("99.90", 2, "150"),
        ("99.85", 4, "500"),
        ("99.80", 1, "75"),
    ]);
    let start = |b: &mut Book, k: usize| {
        let r = b.apply(&Msg::Snapshot {
            instrument: id(),
            seq: 1,
            ts: ts(1),
            bids: &five[..k],
            asks: &[],
        });
        assert!(r.is_ok());
    };
    for (name, k, changes) in [
        (
            "New beyond the edge",
            5,
            vec![ch(Side::Buy, Action::New, "99.70", "5", Some(1))],
        ),
        (
            "Reveal inside the edge",
            5,
            vec![
                ch(Side::Buy, Action::Delete, "99.95", "0", None),
                ch(Side::Buy, Action::Reveal, "99.95", "5", Some(1)),
            ],
        ),
        (
            "OutOfView leaves 4 of 5",
            5,
            vec![ch(Side::Buy, Action::OutOfView, "99.80", "0", None)],
        ),
        (
            "New makes 6 of 5",
            5,
            vec![ch(Side::Buy, Action::New, "100.05", "5", Some(1))],
        ),
        (
            "Reveal on a side of 4: nothing is hidden",
            4,
            vec![ch(Side::Buy, Action::Reveal, "99.75", "5", Some(1))],
        ),
        (
            "New best + OutOfView at the edge",
            5,
            vec![
                ch(Side::Buy, Action::New, "100.05", "5", Some(1)),
                ch(Side::Buy, Action::OutOfView, "99.80", "0", None),
            ],
        ),
        (
            "Delete best + Reveal beyond the edge",
            5,
            vec![
                ch(Side::Buy, Action::Delete, "100", "0", None),
                ch(Side::Buy, Action::Reveal, "99.75", "5", Some(1)),
            ],
        ),
    ] {
        let mut b = book(Depth::Top(5));
        start(&mut b, k);
        let r = b.apply(&Msg::Delta {
            instrument: id(),
            seq: 2,
            ts: ts(2),
            changes: &changes,
        });
        println!("{name}: {}", result(r));
        println!("{}", show(&b));
    }
    expect!(
        r"
        New beyond the edge: fault: window buy 99.7
          [stale (window buy 99.7) seq 1] asks: - bids: 100 3/300, 99.95 1/100, 99.9 2/150, 99.85 4/500, 99.8 1/75 edge 99.8
        Reveal inside the edge: fault: window buy 99.95
          [stale (window buy 99.95) seq 1] asks: - bids: 100 3/300, 99.95 1/100, 99.9 2/150, 99.85 4/500, 99.8 1/75 edge 99.8
        OutOfView leaves 4 of 5: fault: window buy 99.8
          [stale (window buy 99.8) seq 1] asks: - bids: 100 3/300, 99.95 1/100, 99.9 2/150, 99.85 4/500, 99.8 1/75 edge 99.8
        New makes 6 of 5: fault: too deep buy 6 levels
          [stale (too deep buy 6 levels) seq 1] asks: - bids: 100 3/300, 99.95 1/100, 99.9 2/150, 99.85 4/500, 99.8 1/75 edge 99.8
        Reveal on a side of 4: nothing is hidden: fault: window buy 99.75
          [stale (window buy 99.75) seq 1] asks: - bids: 100 3/300, 99.95 1/100, 99.9 2/150, 99.85 4/500
        New best + OutOfView at the edge: ok
          [live seq 2] asks: - bids: 100.05 1/5, 100 3/300, 99.95 1/100, 99.9 2/150, 99.85 4/500 edge 99.85
        Delete best + Reveal beyond the edge: ok
          [live seq 2] asks: - bids: 99.95 1/100, 99.9 2/150, 99.85 4/500, 99.8 1/75, 99.75 1/5 edge 99.75
        "
    );
}

pub(crate) fn replace_cases() {
    let mut b = book(Depth::Full);
    let mut d = Diff::default();
    replace(
        &mut b,
        &mut d,
        "first replace is a snapshot",
        &[lv("99.90", "10", None), lv("100", "20", None)],
        &[lv("100.20", "7", None)],
    );
    replace(
        &mut b,
        &mut d,
        "same again",
        &[lv("100", "20", None), lv("99.90", "10", None)],
        &[lv("100.20", "7", None)],
    );
    replace(
        &mut b,
        &mut d,
        "full depth: absent is delete",
        &[lv("100", "15", None)],
        &[lv("100.20", "7", None), lv("100.25", "1", None)],
    );
    replace(
        &mut b,
        &mut d,
        "duplicate in top: book unchanged",
        &[lv("100", "1", None), lv("100", "2", None)],
        &[],
    );
    replace(
        &mut b,
        &mut d,
        "off tick in top: book unchanged",
        &[lv("100.03", "1", None)],
        &[],
    );
    replace(
        &mut b,
        &mut d,
        "qty 0 in top: book unchanged",
        &[lv("100", "0", None)],
        &[],
    );
    replace(
        &mut b,
        &mut d,
        "orders only change",
        &[lv("100", "15", Some(2))],
        &[lv("100.20", "7", None), lv("100.25", "1", None)],
    );
    replace(&mut b, &mut d, "everything gone", &[], &[]);
    println!(
        "shrinks of the last diff: {}",
        d.shrinks()
            .iter()
            .map(|s| format!("{} {} by {}", s.side, n(s.px), n(s.by)))
            .collect::<Vec<_>>()
            .join(", ")
    );
    println!("{:?}", b.stats());
    expect!(
        r"
        first replace is a snapshot: snapshot seq 1
            new buy 100 20
            new buy 99.9 10
            new sell 100.2 7
          [live seq 1] asks: 100.2 7 bids: 100 20, 99.9 10
        same again: same
          [live seq 1] asks: 100.2 7 bids: 100 20, 99.9 10
        full depth: absent is delete: delta seq 2
            delete buy 99.9
            update buy 100 15
            new sell 100.25 1
          [live seq 2] asks: 100.25 1, 100.2 7 bids: 100 15
        duplicate in top: book unchanged: fault: duplicate buy 100
          [live seq 2] asks: 100.25 1, 100.2 7 bids: 100 15
        off tick in top: book unchanged: fault: off tick 100.03
          [live seq 2] asks: 100.25 1, 100.2 7 bids: 100 15
        qty 0 in top: book unchanged: fault: bad qty buy 100
          [live seq 2] asks: 100.25 1, 100.2 7 bids: 100 15
        orders only change: delta seq 3
            update buy 100 2/15
          [live seq 3] asks: 100.25 1, 100.2 7 bids: 100 2/15
        everything gone: delta seq 4
            delete buy 100
            delete sell 100.2
            delete sell 100.25
          [live seq 4] asks: - bids: -
        shrinks of the last diff: buy 100 by 15, sell 100.2 by 7, sell 100.25 by 1
        Stats { messages: 7, snapshots: 1, deltas: 3, trades: 0, clears: 0, changes: 7, faults: 3, ignored: 0, crossed: 0, time_back: 0 }
        "
    );
}

pub(crate) fn replace_too_deep() {
    let mut d = Diff::default();
    let mut t = book(Depth::Top(2));
    replace(
        &mut t,
        &mut d,
        "Top(2) with 3 levels",
        &[
            lv("100", "1", None),
            lv("99.95", "1", None),
            lv("99.90", "1", None),
        ],
        &[],
    );
    expect!(
        r"
        Top(2) with 3 levels: fault: too deep buy 3 levels
          [stale (too deep buy 3 levels) seq -] asks: - bids: -
        "
    );
}
