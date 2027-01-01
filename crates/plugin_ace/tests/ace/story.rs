//! What is told of a man.

use hotwash_plugin_ace::Story;

use crate::common::{t, Run, Treat};

const LEG: Option<&str> = Some("leftleg");
const ROUND: Option<&str> = Some("B_556x45_Ball");

/// The story of man 2 up to a time: `mm:ss what | by`.
fn told(run: &Run, ms: i64) -> Vec<String> {
    let lines = Story::of(&run.tables()).unwrap().lines(2, t(ms));
    let line = |line: &hotwash_plugin_ace::Line| {
        let seconds = line.t.ms() / 1000;
        let by = line.by.as_ref().map(|by| format!(" | {by}"));
        let by = by.unwrap_or_default();
        format!("{:02}:{:02} {}{by}", seconds / 60, seconds % 60, line.text)
    };
    lines.iter().map(line).collect()
}

fn bandage(ms: i64, medic: u32) -> Treat {
    (ms, 2, Some(medic), "bandage", None, LEG, true)
}

#[test]
fn a_story_tells_wounds_treatment_and_death_in_order() {
    let run = Run {
        wounds: vec![
            (
                99_400,
                2,
                "leftleg",
                "VelocityWound",
                "large",
                Some(4),
                ROUND,
            ),
            (99_000, 2, "leftleg", "Contusion", "minor", Some(4), ROUND),
            (99_000, 3, "head", "Cut", "minor", Some(4), ROUND),
            (150_000, 2, "body", "Cut", "medium", None, None),
        ],
        out: vec![(130_000, 2, false), (100_000, 2, true)],
        treats: Some(vec![
            bandage(122_000, 1),
            bandage(118_000, 1),
            (
                108_000,
                2,
                Some(1),
                "tourniquet",
                Some("ACE_tourniquet"),
                LEG,
                true,
            ),
            (
                114_000,
                2,
                Some(1),
                "medicine",
                Some("ACE_morphine"),
                LEG,
                true,
            ),
            (125_000, 2, Some(1), "bandage", None, Some("body"), false),
            (128_000, 2, Some(1), "bandage", None, Some("body"), true),
        ]),
        deaths: vec![(180_100, 2, Some(4), "CardiacArrest:Bleedout")],
        kills: vec![(180_000, 2, 4)],
        ..Run::default()
    };
    let want = [
        "01:39 left leg, 2 wounds, worst: large velocity wound | Dora, 5.56 mm",
        "01:40 unconscious",
        "01:48 tourniquet, left leg | Anna",
        "01:54 morphine | Anna",
        "01:58 bandage ×2, left leg | Anna",
        "02:05 bandage broken off, body | Anna",
        "02:08 bandage, body | Anna",
        "02:10 awake",
        "02:30 body, medium cut",
        "03:00 dead: bled out | Dora",
    ];
    assert_eq!(told(&run, 200_000), want);
    assert_eq!(told(&run, 98_999), [""; 0]);
}

#[test]
fn what_is_not_known_is_left_out() {
    let run = Run {
        wounds: vec![
            (1000, 2, "leftleg", "Frostbite", "minor", None, None),
            (
                5000,
                2,
                "head",
                "Cut",
                "large",
                None,
                Some("B_12Gauge_Pellets"),
            ),
            (
                9000,
                2,
                "head",
                "Cut",
                "large",
                Some(77),
                Some("B_999x1_Ball"),
            ),
        ],
        treats: Some(vec![
            (11_000, 2, None, "medicine", Some("Xyz_pills"), None, true),
            (22_000, 2, None, "bandage", None, None, true),
            (
                33_000,
                2,
                Some(2),
                "iv",
                Some("ACE_salineIV_500"),
                None,
                true,
            ),
            (44_000, 2, Some(2), "iv", None, None, true),
        ]),
        ..Run::default()
    };
    let want = [
        "00:01 left leg, small Frostbite",
        "00:05 head, large cut",
        "00:09 head, large cut",
        "00:11 Xyz_pills",
        "00:22 bandage",
        "00:33 saline 500 ml | self",
        "00:44 IV | self",
    ];
    assert_eq!(told(&run, 60_000), want);
}

#[test]
fn a_group_counts_only_up_to_the_moment() {
    let cpr = |ms| (ms, 2, Some(1), "cpr", None, None, true);
    let run = Run {
        treats: Some(vec![
            bandage(118_000, 1),
            bandage(120_000, 3),
            bandage(122_000, 1),
            bandage(131_000, 1),
            bandage(142_000, 1),
            cpr(200_000),
            cpr(230_000),
            cpr(261_000),
        ]),
        ..Run::default()
    };
    let carl = "02:00 bandage, left leg | Carl";
    for (ms, want) in [
        (119_000, &["01:58 bandage, left leg | Anna"][..]),
        (121_999, &["01:58 bandage, left leg | Anna", carl]),
        (122_000, &["01:58 bandage ×2, left leg | Anna", carl]),
        (131_000, &["01:58 bandage ×3, left leg | Anna", carl]),
    ] {
        assert_eq!(told(&run, ms), want, "at {ms}");
    }
    let later = [
        "02:22 bandage, left leg | Anna",
        "03:20 CPR ×2 | Anna",
        "04:21 CPR | Anna",
    ];
    assert_eq!(told(&run, 300_000)[2..], later);
}

#[test]
fn his_death_ends_the_story() {
    let wound = |ms| (ms, 2, "head", "Cut", "large", None, None);
    let mut run = Run {
        // The recorder sees the wound that killed him a moment later.
        wounds: vec![wound(50_300), wound(52_000)],
        out: vec![(40_000, 2, true), (55_000, 2, false)],
        treats: Some(vec![bandage(56_000, 1)]),
        kills: vec![(50_000, 2, 2)],
        ..Run::default()
    };
    let before = ["00:40 unconscious", "00:50 head, large cut"];
    let dead = |run: &Run, last: &str| {
        let lines = told(run, 90_000);
        assert_eq!(lines[..2], before);
        assert_eq!(lines[2..], [last]);
    };
    // A vehicle that blows up kills without a word of ACE.
    dead(&run, "00:50 dead");
    run.deaths = vec![(51_900, 2, None, "FatalInjury:Death")];
    dead(&run, "00:50 dead: fatal wound");
    // So ACE calls every death that is not its own, also when a player leaves or respawns.
    run.deaths = vec![(51_900, 2, None, "#scripted")];
    dead(&run, "00:50 dead");
}

#[test]
fn the_wound_that_knocked_him_out_is_told_first() {
    // ACE makes him unconscious before the recorder has read the wound.
    for (late, want) in [
        (900, ["00:40 head, large cut", "00:40 unconscious"]),
        (1001, ["00:40 unconscious", "00:41 head, large cut"]),
    ] {
        let run = Run {
            wounds: vec![(40_000 + late, 2, "head", "Cut", "large", None, None)],
            out: vec![(40_000, 2, true)],
            ..Run::default()
        };
        assert_eq!(told(&run, 90_000), want, "{late} ms");
    }
}

#[test]
fn a_fall_is_no_wound_by_himself() {
    // ACE names the man himself for what nobody did to him.
    let wound = |ms, by, ammo| (ms, 2, "head", "Cut", "large", Some(by), Some(ammo));
    let run = Run {
        wounds: vec![
            wound(1000, 2, "falling"),
            wound(5000, 2, "vehiclecrash"),
            wound(9000, 1, "collision"),
            wound(13_000, 2, "GrenadeHand"),
        ],
        ..Run::default()
    };
    let want = [
        "00:01 head, large cut | fall",
        "00:05 head, large cut | vehicle crash",
        "00:09 head, large cut | Anna, collision",
        "00:13 head, large cut | self",
    ];
    assert_eq!(told(&run, 60_000), want);
}

#[test]
fn only_the_last_twenty_lines_are_told() {
    let wound = |i: i64| (i * 5000, 2, "head", "Cut", "large", None, None);
    let run = Run {
        wounds: (1..=25).map(wound).collect(),
        ..Run::default()
    };
    let lines = told(&run, 200_000);
    assert_eq!(lines.len(), 20);
    assert_eq!(lines[0], "00:30 head, large cut");
    assert_eq!(lines[19], "02:05 head, large cut");
}

#[test]
fn a_run_without_the_treatment_table_says_so() {
    let mut run = Run {
        out: vec![(40_000, 2, true)],
        ..Run::default()
    };
    assert!(!Story::of(&run.tables()).unwrap().has_treatment());
    assert_eq!(told(&run, 90_000), ["00:40 unconscious"]);
    run.treats = Some(Vec::new());
    assert!(Story::of(&run.tables()).unwrap().has_treatment());
}
