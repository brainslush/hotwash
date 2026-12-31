//! The time a person watches.
#![expect(clippy::unwrap_used, reason = "tests: a panic is the failure")]

use hotwash_plugin_api::view_core::MissionTime;
use hotwash_web::{clock, Player, Speed};

const T0: i64 = 60_000;
const END: i64 = 600_000;

fn time(ms: i64) -> MissionTime {
    MissionTime::try_from(ms).unwrap()
}

fn player(at: i64) -> Player {
    Player::new(time(T0), time(END), time(at))
}

/// Pictures 100 ms apart from `from` on, that many.
fn pictures(player: &mut Player, from: f64, count: u32, is_loaded: bool) {
    for i in 0..count {
        player.tick(from + f64::from(i) * 100.0, is_loaded);
    }
}

#[test]
fn playing_moves_by_the_speed() {
    let mut player = player(100_000);
    pictures(&mut player, 0.0, 5, true);
    assert_eq!(player.t(), time(100_000), "paused at first");
    assert_eq!(player.speed(), Speed::X10);
    player.toggle();
    player.tick(500.0, true);
    assert_eq!(player.t(), time(101_000));
    player.set_speed(Speed::X1);
    player.tick(600.0, true);
    assert_eq!(player.t(), time(101_100));
    player.toggle();
    player.tick(700.0, true);
    assert_eq!((player.t(), player.is_playing()), (time(101_100), false));
}

#[test]
fn time_stands_still_while_loading() {
    let mut player = player(100_000);
    player.toggle();
    pictures(&mut player, 0.0, 50, false);
    assert_eq!(player.t(), time(100_000));
    player.tick(5000.0, true);
    assert_eq!(player.t(), time(101_000), "the wait is not made up");
}

#[test]
fn a_long_pause_between_pictures_counts_250_ms() {
    let mut player = player(100_000);
    player.set_speed(Speed::X1);
    player.toggle();
    player.tick(0.0, true);
    player.tick(3_600_000.0, true);
    assert_eq!(player.t(), time(100_250));
}

#[test]
fn it_stops_at_the_end() {
    let mut player = player(END - 500);
    player.toggle();
    pictures(&mut player, 0.0, 3, true);
    assert_eq!((player.t(), player.is_playing()), (time(END), false));
    player.toggle();
    assert_eq!(player.t(), time(T0), "playing again starts from the start");
    assert!(player.is_playing());
}

#[test]
fn a_run_without_length_never_plays() {
    let mut player = Player::new(time(T0), time(T0), time(T0));
    player.toggle();
    pictures(&mut player, 0.0, 3, true);
    assert_eq!((player.t(), player.is_playing()), (time(T0), false));
}

#[test]
fn every_jump_stays_in_the_run() {
    assert_eq!(player(9_999_999).t(), time(END));
    let mut player = player(0);
    assert_eq!(player.t(), time(T0));
    player.by(-5000);
    assert_eq!(player.t(), time(T0));
    player.go(time(9_999_999));
    player.by(5000);
    assert_eq!(player.t(), time(END));
    player.by(i64::MIN);
    assert_eq!(player.t(), time(T0));
}

#[test]
fn a_dragged_time_jumps_when_it_rests() {
    let mut player = player(100_000);
    player.toggle();
    player.tick(0.0, true);
    player.drag(0.0, time(300_000));
    player.tick(249.0, true);
    assert_eq!((player.shown(), player.t()), (time(300_000), time(100_000)));
    player.drag(249.0, time(400_000));
    player.tick(490.0, true);
    assert_eq!(player.t(), time(100_000), "a move starts the wait again");
    player.tick(499.0, true);
    assert_eq!((player.shown(), player.t()), (time(400_000), time(400_000)));
    player.tick(700.0, true);
    assert_eq!(player.t(), time(400_000), "the finger still holds it");
    player.let_go(time(400_000));
    player.tick(800.0, true);
    assert_eq!(player.t(), time(401_000), "then it plays on");
}

#[test]
fn winding_holds_the_time_and_outruns_playing() {
    for (speed, step) in [(Speed::X10, 5000), (Speed::X20, 5000), (Speed::X60, 15_000)] {
        let mut player = player(300_000);
        player.set_speed(speed);
        player.toggle();
        player.tick(0.0, true);
        player.wind(5000);
        assert_eq!(player.t(), time(305_000), "a tap is one step at any speed");
        player.tick(100.0, true);
        assert_eq!(player.t(), time(305_000), "playing waits");
        assert!(player.is_playing());
        player.wind(5000);
        assert_eq!(player.t(), time(305_000 + step), "{speed:?}");
        player.wind(-5000);
        assert_eq!(player.t(), time(305_000), "back is as fast");
        player.stop_winding();
        player.tick(200.0, true);
        let on = i64::from(speed.times()) * 100;
        assert_eq!(player.t(), time(305_000 + on), "then it plays on");
    }
}

#[test]
fn letting_go_jumps_at_once() {
    let mut player = player(100_000);
    player.drag(0.0, time(300_000));
    player.let_go(time(310_000));
    assert_eq!((player.shown(), player.t()), (time(310_000), time(310_000)));
}

#[test]
fn the_clock_has_hours_and_two_digits() {
    for (ms, text) in [(0, "0:00:00"), (7999, "0:00:07"), (4_205_000, "1:10:05")] {
        assert_eq!(clock(time(ms)), text);
    }
}

#[test]
fn a_speed_is_read_as_it_is_written() {
    for speed in Speed::ALL {
        assert_eq!(speed.times().to_string().parse(), Ok(speed));
    }
    assert!("3".parse::<Speed>().is_err());
}
