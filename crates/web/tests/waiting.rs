//! When a person is told that a run loads.

use hotwash_web::{Wait, Waiting};

#[test]
fn loading_is_told_after_a_moment() {
    let mut waiting = Waiting::default();
    for (now_ms, is_loaded, has_trouble, want) in [
        (0.0, false, false, Wait::Nothing),
        (299.0, false, false, Wait::Nothing),
        (300.0, false, false, Wait::Loading),
        (400.0, true, false, Wait::Nothing),
        (500.0, false, false, Wait::Nothing),
        (700.0, false, false, Wait::Nothing),
        (710.0, false, true, Wait::NoAnswer),
        (900.0, false, false, Wait::Loading),
    ] {
        let told = waiting.tell(now_ms, is_loaded, has_trouble);
        assert_eq!(told, want, "at {now_ms} ms");
    }
}
