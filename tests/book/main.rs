mod apply;
mod attrib;
mod common;
mod ladder;
mod random;
mod window;

use apply::{crossed_and_window, delta_faults, deltas, snapshots, specs, trades_and_clears};
use attrib::{trades_vs_cancels, window_shrinks};
use ladder::{growth_and_negative, range_moves, span_limit};
use random::replace_then_replay;
use window::{ahead_and_edges, depth_window, replace_cases, replace_too_deep, window_faults};

expect_test::main!(
    specs,
    snapshots,
    deltas,
    delta_faults,
    crossed_and_window,
    trades_and_clears,
    depth_window,
    ahead_and_edges,
    window_faults,
    replace_cases,
    replace_too_deep,
    span_limit,
    range_moves,
    growth_and_negative,
    trades_vs_cancels,
    window_shrinks,
    replace_then_replay,
);
