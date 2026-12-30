//! A made-up mission in which squads meet, part, pass and mix, each case at its own place. It is there
//! to see who the viewer takes to be together.

use std::path::{Path, PathBuf};

use hotwash_writer::{RunMeta, WriteError};

use crate::rows::Rows;

/// How long the mission is; who has arrived before stays there.
const END_S: u32 = 2400;
/// From place to place, so far that nobody is near to the men of another one.
const APART_M: f64 = 6000.0;
const SQUAD: u32 = 6;

/// One case, and the men in it.
#[derive(Debug, Clone)]
pub struct Meeting {
    /// What it is about.
    pub name: &'static str,
    /// When its men have arrived, in seconds; it begins with the mission.
    pub until_s: u32,
    /// Squads of 6, one after the other.
    pub men: Vec<Walker>,
}

/// A second, and the metres to the east and north to be at then.
type Stop = [f64; 3];

/// A man on his way.
#[derive(Debug, Clone)]
pub struct Walker {
    /// His number, not used again in the mission.
    pub id: u32,
    /// His squad.
    pub group: u32,
    way: Vec<Stop>,
    beside: [f64; 2],
    /// How far he sways, and where in it he begins.
    sway: [f64; 3],
}

impl Walker {
    /// Where he is, in metres to the east and north.
    #[must_use]
    pub fn at(&self, second: u32) -> [f32; 2] {
        let t = f64::from(second);
        let next = self.way.partition_point(|stop| stop[0] < t);
        let at = |i: usize| self.way.get(i).or(self.way.last()).copied();
        let (from, to) = (at(next.saturating_sub(1)), at(next));
        let (from, to) = (from.unwrap_or_default(), to.unwrap_or_default());
        let part = if to[0] > from[0] {
            (t - from[0]) / (to[0] - from[0])
        } else {
            0.0
        };
        let [far, east, north] = self.sway;
        let sway = [
            far * (t / 17.0 + east).sin(),
            far * (t / 13.0 + north).cos(),
        ];
        #[expect(clippy::cast_possible_truncation, reason = "metres")]
        [0, 1].map(|i| {
            let on_way = from[i + 1] + (to[i + 1] - from[i + 1]) * part;
            (on_way + self.beside[i] + sway[i]) as f32
        })
    }
}

/// Puts men into squads and squads into cases.
#[derive(Default)]
struct Cast {
    meetings: Vec<Meeting>,
    men: u32,
    groups: u32,
}

impl Cast {
    /// A case with a way for each man; `beside` and `sway` are for his squad and his place in the case.
    fn add(
        &mut self,
        name: &'static str,
        until_s: u32,
        ways: Vec<Vec<Stop>>,
        stand: fn(f64, f64) -> ([f64; 2], [f64; 3]),
    ) {
        let place = f64::from(u8::try_from(self.meetings.len()).unwrap_or(0));
        let middle = [place % 3.0, (place / 3.0).floor()].map(|i| 1500.0 + i * APART_M);
        let mut men = Vec::new();
        for (i, mut way) in (0..).zip(ways) {
            for stop in &mut way {
                stop[1] += middle[0];
                stop[2] += middle[1];
            }
            let (beside, sway) = stand(f64::from(i / SQUAD), f64::from(i));
            men.push(Walker {
                id: self.men + i + 1,
                group: self.groups + i / SQUAD + 1,
                way,
                beside,
                sway,
            });
        }
        self.men = men.last().map_or(self.men, |man| man.id);
        self.groups = men.last().map_or(self.groups, |man| man.group);
        self.meetings.push(Meeting { name, until_s, men });
    }

    /// A case with a way for each squad.
    fn squads(&mut self, name: &'static str, until_s: u32, squads: &[Vec<Stop>]) {
        let ways = squads
            .iter()
            .flat_map(|way| (0..SQUAD).map(|_| way.clone()));
        self.add(name, until_s, ways.collect(), in_a_ring);
    }
}

fn in_a_ring(squad: f64, man: f64) -> ([f64; 2], [f64; 3]) {
    let man = man % f64::from(SQUAD);
    let beside = [12.0 * man.cos(), 12.0 * man.sin()];
    (beside, [4.0, squad * 2.0 + man, squad + man])
}

fn in_a_crowd(_: f64, man: f64) -> ([f64; 2], [f64; 3]) {
    let far = 6.0 + man % 4.0 * 4.0;
    let turn = man * 2.4;
    ([far * turn.cos(), far * turn.sin()], [3.0, man, man])
}

/// The cases of the mission. All begin with it.
#[must_use]
pub fn meetings() -> Vec<Meeting> {
    let mut cast = Cast::default();
    let to = |stops: &[Stop]| stops.to_vec();
    let meet = [
        to(&[
            [0., 0., 0.],
            [300., 600., 0.],
            [900., 600., 0.],
            [1200., 0., 0.],
        ]),
        to(&[
            [0., 1200., 0.],
            [300., 640., 0.],
            [900., 640., 0.],
            [1200., 1200., 0.],
        ]),
    ];
    cast.squads("meet and part", 1200, &meet);
    let pass = [
        to(&[[0., 0., 0.], [600., 1500., 0.]]),
        to(&[[0., 1500., 40.], [600., 0., 40.]]),
    ];
    cast.squads("pass by", 600, &pass);
    let turns = [
        to(&[[0., 600., 600.]]),
        to(&[
            [0., 0., 600.],
            [300., 560., 600.],
            [700., 560., 600.],
            [1000., 0., 600.],
        ]),
        to(&[
            [300., 1200., 600.],
            [600., 640., 600.],
            [1200., 640., 600.],
            [1500., 1200., 600.],
        ]),
        to(&[[800., 600., 1300.], [1100., 600., 650.]]),
    ];
    cast.squads("by turns", 1500, &turns);
    let steps = |every: f64, count: u8, on: f64, [north, swing]: [f64; 2]| {
        let stop = |i: u8| {
            let i = f64::from(i);
            let side = if i % 2.0 > 0.0 { swing } else { -swing };
            [i * every, i * on, north + side]
        };
        (0..count).map(stop).collect::<Vec<Stop>>()
    };
    let beside = [
        to(&[[0., 0., 0.], [1200., 2400., 0.]]),
        steps(100., 13, 200., [150., 18.]),
    ];
    cast.squads("side by side", 1200, &beside);
    let mut third = steps(200., 7, 0., [20., 0.]);
    for (stop, east) in third.iter_mut().zip([60., 130.].iter().cycle()) {
        stop[1] = *east;
    }
    let between = [to(&[[0., 0., 0.]]), to(&[[0., 190., 0.]]), third];
    cast.squads("between two", 1200, &between);
    let behind = |k: u8| {
        let east = -100.0 * f64::from(k);
        to(&[[0., east, 0.], [1200., 2400. + east, 0.]])
    };
    cast.squads("column", 1200, &(0..6).map(behind).collect::<Vec<_>>());
    let ahead = |east: f64| to(&[[0., east, 0.], [1200., 1200. + east, 0.]]);
    let round = [
        [0., 30., 0.],
        [200., 230., 0.],
        [500., 500., 400.],
        [800., 800., 400.],
        [1100., 1130., 0.],
        [1200., 1230., 0.],
    ];
    let flank = (0..2 * SQUAD).map(|i| match i {
        0..6 => ahead(0.),
        6..9 => ahead(30.),
        _ => to(&round),
    });
    cast.add("flank", 1200, flank.collect(), |_, man| {
        in_a_ring((man / 6.0).floor(), man)
    });
    cast.add(
        "mixed teams",
        END_S,
        (0..4 * SQUAD).map(mixed).collect(),
        in_a_crowd,
    );
    let helpers = (0..3 * SQUAD).map(|i| {
        let own = f64::from(i / SQUAD) * 130.;
        match i {
            4 | 5 => to(&[
                [200., own, 0.],
                [260., 130., 0.],
                [900., 130., 0.],
                [960., own, 0.],
            ]),
            _ => to(&[[0., own, 0.]]),
        }
    });
    cast.add("two helpers", 960, helpers.collect(), in_a_crowd);
    cast.meetings
}

/// All start together, go to four sites in teams of men from every squad, change to other teams, and
/// come back, each at his own time.
fn mixed(man: u32) -> Vec<Stop> {
    let site = |team: u32| match team % 4 {
        0 => [500., 0.],
        1 => [0., 500.],
        2 => [-500., 0.],
        _ => [0., -500.],
    };
    let (team, squad) = (man % 4, man / SQUAD);
    let (first, second) = (site(team), site(team + squad));
    let (later, last) = (f64::from(team) * 60., f64::from(squad) * 45.);
    vec![
        [180. + later, 0., 0.],
        [360. + later, first[0], first[1]],
        [900. + last, first[0], first[1]],
        [1150. + last, second[0], second[1]],
        [1700. + later, second[0], second[1]],
        [2000. + later, 0., 0.],
    ]
}

/// Writes the finished run `meet` into a folder of runs and gives its own folder. All its men are
/// of the west; it lies within 18 km.
///
/// # Errors
/// [`WriteError`], also when the run is there already.
pub fn write_meetings(runs: &Path) -> Result<PathBuf, WriteError> {
    let mut rows = Rows::default();
    let mut squads = 0;
    for meeting in meetings() {
        for man in &meeting.men {
            if man.group > squads {
                squads = man.group;
                rows.group(squads, "west", &format!("Squad {squads}"));
            }
            rows.man(man.id, man.group, "west", "Gustav", false);
            for t in (0..=END_S).step_by(5) {
                let (at, next) = (man.at(t), man.at(t + 1));
                let speed = [next[0] - at[0], next[1] - at[1]];
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "0 to 359"
                )]
                let heading = speed[0].atan2(speed[1]).to_degrees().rem_euclid(360.0) as u32;
                rows.sample(f64::from(t), man.id, at, heading % 360, speed, 0);
            }
        }
    }
    let meta = RunMeta {
        mission: "made_up_meetings".into(),
        world: "meadow".into(),
        world_version: None,
        started_utc: "2026-12-02T18:00:00Z".into(),
        t0: 0,
        tags: serde_json::json!({}),
        settings: serde_json::json!({"gap_s": 5}),
    };
    rows.write(runs, "meet", &meta, [], END_S.into())
}
