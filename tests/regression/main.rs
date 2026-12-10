//! Regression tests for yofi's rendering pipeline.
//!
//! These tests render headlessly to a buffer and compare against stored reference snapshots.
//! With YOFI_BLESS=1 env, snapshot images are overwritten.
//! Snapshots are stored as PNG files in `tests/fixtures/` and can be viewed directly.
//!
//! On mismatch, `<name>.new.png` and `<name>.diff.png` are saved next to the fixture for
//! inspection. The diff highlights changed pixels in red.

mod snap;
use snap::{
    run_partial_matches_full, run_regression, run_regression_with_padding, test_entries,
    test_entries_with_long_name, Action,
};

#[test]
fn initial() {
    run_regression("initial", test_entries(), &[]);
}

#[test]
fn search() {
    run_regression("search", test_entries(), &[Action::Type("fire")]);
}

#[test]
fn nav_down() {
    run_regression(
        "nav_down",
        test_entries(),
        &[Action::NextItem, Action::NextItem],
    );
}

#[test]
fn search_then_nav() {
    run_regression(
        "search_then_nav",
        test_entries(),
        &[Action::Type("te"), Action::NextItem],
    );
}

#[test]
fn long_name() {
    run_regression_with_padding("long_name", test_entries_with_long_name(), &[], (20, 10));
}

#[test]
fn long_input() {
    run_regression_with_padding(
        "long_input",
        test_entries(),
        &[Action::Type(
            "very long input string that goes well past the input width",
        )],
        (20, 10),
    );
}

#[test]
fn marquee_long_selected() {
    // Past the 1s initial pause, scroll should be mid-animation.
    run_regression(
        "marquee_long_selected",
        test_entries_with_long_name(),
        &[Action::SimulateFrames {
            count: 120,
            fps: 60,
        }],
    );
}

const BORDER_CONFIG: &str = r##"
bg_border_color = "#ff0000"
bg_border_width = 4.0
corner_radius = "20"
"##;

fn long_entry() -> String {
    test_entries_with_long_name().remove(0)
}

#[test]
fn marquee_partial_matches_full() {
    run_partial_matches_full("marquee_partial", "", test_entries_with_long_name(), &[]);
}

#[test]
fn marquee_partial_matches_full_below_other_item() {
    let mut entries = test_entries();
    entries.insert(1, long_entry());
    run_partial_matches_full("marquee_partial_mid", "", entries, &[Action::NextItem]);
}

#[test]
fn marquee_partial_matches_full_with_border() {
    let mut entries = test_entries();
    entries.insert(1, long_entry());
    run_partial_matches_full(
        "marquee_partial_border",
        BORDER_CONFIG,
        entries,
        &[Action::NextItem],
    );
}

#[test]
fn marquee_partial_matches_full_last_row_adaptive() {
    let mut entries = test_entries();
    entries.truncate(3);
    entries.push(long_entry());
    let config = format!("adaptive_height = true\n{BORDER_CONFIG}");
    run_partial_matches_full(
        "marquee_partial_last_adaptive",
        &config,
        entries,
        &[Action::NextItem, Action::NextItem, Action::NextItem],
    );
}

#[test]
fn marquee_partial_matches_full_last_row_scrolled() {
    let mut entries = test_entries();
    entries.insert(5, long_entry());
    let config = format!("height = 200\n{BORDER_CONFIG}");
    run_partial_matches_full(
        "marquee_partial_last_scrolled",
        &config,
        entries,
        &[
            Action::NextItem,
            Action::NextItem,
            Action::NextItem,
            Action::NextItem,
            Action::NextItem,
        ],
    );
}
