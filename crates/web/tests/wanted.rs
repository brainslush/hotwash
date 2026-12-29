//! Which pieces are asked for and when.

use hotwash_web::{choose, MapNote, Wanted};

/// Asks as if the view had rested long.
fn ask(wanted: &mut Wanted<u32>, now_ms: f64) -> Vec<u32> {
    wanted.next(now_ms, true).ask
}

const NONE: [u32; 0] = [];

#[test]
fn a_view_asks_after_it_rested() {
    let mut wanted = Wanted::new(0);
    wanted.view(1000.0, vec![3, 1, 2]);
    assert_eq!(ask(&mut wanted, 1129.0), NONE);
    wanted.view(1129.0, vec![3, 1, 2]);
    assert_eq!(wanted.next(1130.0, false).ask, NONE);
    assert_eq!(ask(&mut wanted, 1130.0), [3, 1, 2]);

    let mut wanted = Wanted::new(0);
    wanted.view(1000.0, vec![1]);
    wanted.view(1100.0, vec![2]);
    assert_eq!(ask(&mut wanted, 1200.0), NONE);
    assert_eq!(ask(&mut wanted, 1230.0), [2]);
}

#[test]
fn nothing_is_asked_twice_and_six_at_most_at_once() {
    let mut wanted = Wanted::new(1000);
    wanted.view(0.0, (0..9).collect());
    assert_eq!(ask(&mut wanted, 200.0), [0, 1, 2, 3, 4, 5]);
    assert_eq!(ask(&mut wanted, 300.0), NONE);
    wanted.arrived(4, 10);
    wanted.arrived(0, 10);
    assert_eq!(ask(&mut wanted, 400.0), [6, 7]);
    // Back in view, and still here.
    wanted.view(500.0, vec![]);
    wanted.view(600.0, vec![4]);
    assert_eq!(ask(&mut wanted, 800.0), NONE);
}

#[test]
fn what_nobody_wants_any_more_is_stopped() {
    let mut wanted = Wanted::new(0);
    wanted.view(0.0, (0..6).collect());
    ask(&mut wanted, 200.0);
    wanted.view(300.0, vec![5, 6, 7]);
    let next = wanted.next(500.0, true);
    assert_eq!((next.ask, next.stop), (vec![6, 7], vec![0, 1, 2, 3, 4]));
    // Its request ends with an error, which says nothing about the piece.
    wanted.failed(500.0, 0);
    wanted.view(600.0, vec![0]);
    assert_eq!(ask(&mut wanted, 800.0), [0]);
}

#[test]
fn a_failed_piece_waits_longer_each_time_and_does_not_hold_up_others() {
    let mut wanted = Wanted::new(0);
    wanted.view(0.0, vec![1, 2]);
    assert_eq!(ask(&mut wanted, 200.0), [1, 2]);
    wanted.arrived(2, 10);
    let mut now = 200.0;
    for wait in [2.0, 4.0, 8.0, 16.0, 30.0, 30.0] {
        wanted.failed(now, 1);
        assert_eq!(ask(&mut wanted, now + wait * 1000.0 - 1.0), NONE);
        now += wait * 1000.0;
        assert_eq!(ask(&mut wanted, now), [1]);
    }
    wanted.view(now, vec![1, 3]);
    assert_eq!(ask(&mut wanted, now + 200.0), [3]);
}

#[test]
fn the_progress_ends_when_all_is_here_or_failed_or_the_person_has_moved_on() {
    let mut wanted = Wanted::new(1000);
    assert_eq!(wanted.progress(), None);
    wanted.view(0.0, vec![1, 2, 3]);
    assert_eq!(wanted.progress(), Some((0, 3)));
    ask(&mut wanted, 200.0);
    wanted.arrived(1, 10);
    assert_eq!(wanted.progress(), Some((1, 3)));
    wanted.view(300.0, vec![1]);
    assert_eq!(wanted.progress(), None);
    wanted.view(400.0, vec![1, 2]);
    wanted.failed(500.0, 2);
    assert_eq!(wanted.progress(), None);
    ask(&mut wanted, 2500.0);
    assert_eq!(wanted.progress(), Some((1, 2)));
}

#[test]
fn the_longest_unused_go_first_and_never_what_is_in_view() {
    let mut wanted = Wanted::new(25);
    for key in 1..=4 {
        wanted.view(f64::from(key), vec![key]);
        wanted.arrived(key, 10);
    }
    wanted.view(5.0, vec![1]);
    assert_eq!(wanted.dropped(), [2, 3]);
    assert_eq!(wanted.dropped(), NONE);
    wanted.view(6.0, vec![5, 6, 7]);
    for key in 5..=7 {
        wanted.arrived(key, 10);
    }
    assert_eq!(wanted.dropped(), [4, 1]);
}

#[test]
fn other_version_and_no_map_are_told() {
    let there = ["bb".to_owned(), "aa".to_owned()];
    for (played, there, want, note) in [
        (Some("aa"), &there[..], Some("aa"), MapNote::AsPlayed),
        (Some("AA"), &there, Some("aa"), MapNote::AsPlayed),
        (Some("cc"), &there, Some("bb"), MapNote::OtherVersion),
        (None, &there, Some("bb"), MapNote::OtherVersion),
        (Some("aa"), &[], None, MapNote::NoMap),
    ] {
        let (version, told) = choose(played, there);
        assert_eq!((version.as_deref(), told), (want, note), "{played:?}");
    }
}

#[test]
fn a_piece_without_an_answer_makes_room_and_has_longer_the_next_time() {
    let mut wanted = Wanted::new(0);
    wanted.view(0.0, (0..7).collect());
    assert_eq!(ask(&mut wanted, 1000.0), [0, 1, 2, 3, 4, 5]);
    assert_eq!(wanted.next(30_999.0, true).stop, NONE);
    let next = wanted.next(31_000.0, true);
    assert_eq!((next.stop, next.ask), (vec![0, 1, 2, 3, 4, 5], vec![6]));
    assert_eq!(ask(&mut wanted, 33_000.0), [0, 1, 2, 3, 4]);
    let next = wanted.next(92_999.0, true);
    assert_eq!((next.stop, next.ask), (vec![6], vec![5]));
    assert_eq!(wanted.next(93_000.0, true).stop, [0, 1, 2, 3, 4]);
}

#[test]
fn a_view_is_ready_when_no_piece_comes_for_the_first_time() {
    let mut wanted = Wanted::new(0);
    wanted.view(0.0, vec![2, 1, 3]);
    assert_eq!(wanted.ready([2, 1, 3]), None);
    ask(&mut wanted, 200.0);
    wanted.arrived(2, 10);
    wanted.arrived(1, 10);
    assert_eq!(wanted.ready([2, 1, 3]), None);
    // Always in the same order, so that a moved view with the same pieces is the same.
    assert_eq!(wanted.ready([2, 1]), Some(vec![1, 2]));
    assert_eq!(wanted.ready([1, 2]), Some(vec![1, 2]));
    // One that fails does not hold up the others, also while it is asked for again.
    wanted.failed(300.0, 3);
    assert_eq!(
        (wanted.ready([2, 1, 3]), wanted.missing()),
        (Some(vec![1, 2]), 1)
    );
    assert_eq!(ask(&mut wanted, 2300.0), [3]);
    assert_eq!(
        (wanted.ready([2, 1, 3]), wanted.missing()),
        (Some(vec![1, 2]), 1)
    );
    wanted.arrived(3, 10);
    assert_eq!(
        (wanted.ready([2, 1, 3]), wanted.missing()),
        (Some(vec![1, 2, 3]), 0)
    );
}
