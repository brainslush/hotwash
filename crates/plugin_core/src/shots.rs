//! Shots: a line that fades.

use hotwash_plugin_api::arrow_array::types::{Float32Type, Int64Type, UInt32Type};
use hotwash_plugin_api::arrow_array::Array;
use hotwash_plugin_api::{Line, Share, TableError, Tables, Tone};

use crate::options::Filter;
use crate::roster::Roster;

/// How long a shot shows.
pub(crate) const SHOWN_MS: u16 = 2000;
/// How long the line of a shot is whose impact nobody saw.
const UNSEEN_M: f32 = 200.0;

#[derive(Debug)]
struct Shot {
    t: i64,
    shooter: u32,
    from: [f32; 2],
    to: [f32; 2],
}

/// The shots of a window in the order of time.
#[derive(Debug)]
pub(crate) struct Shots(Vec<Shot>);

impl Shots {
    /// None while their table is not there.
    pub(crate) fn of(tables: &Tables) -> Result<Self, TableError> {
        let mut all = Vec::new();
        let table = match tables.table("core.shot") {
            Err(TableError::Missing { .. }) => return Ok(Self(all)),
            table => table?,
        };
        for batch in table.batches() {
            let t = batch.numbers::<Int64Type>("t")?;
            let shooter = batch.numbers::<UInt32Type>("u")?;
            let number = |column| batch.numbers::<Float32Type>(column);
            let (x, y, azimuth) = (number("x")?, number("y")?, number("az")?);
            let (impact_x, impact_y) = (number("impact_x")?, number("impact_y")?);
            for i in 0..batch.rows() {
                let from = [x.value(i), y.value(i)];
                let to = if impact_x.is_null(i) || impact_y.is_null(i) {
                    let (east, north) = azimuth.value(i).to_radians().sin_cos();
                    [from[0] + UNSEEN_M * east, from[1] + UNSEEN_M * north]
                } else {
                    [impact_x.value(i), impact_y.value(i)]
                };
                if from.iter().chain(&to).all(|n| n.is_finite()) {
                    all.push(Shot {
                        t: t.value(i),
                        shooter: shooter.value(i),
                        from,
                        to,
                    });
                }
            }
        }
        all.sort_by_key(|shot| shot.t);
        Ok(Self(all))
    }

    /// The lines of the shots that still show.
    pub(crate) fn at(&self, t: i64, roster: &Roster, filter: Filter) -> Vec<Line> {
        let from = self.0.partition_point(|s| s.t <= t - i64::from(SHOWN_MS));
        let to = self.0.partition_point(|s| s.t <= t);
        let passes = |shot: &&Shot| {
            let side = roster.side_at(shot.shooter, shot.t);
            filter.passes(side, roster.group_at(shot.shooter, shot.t))
        };
        let line = |shot: &Shot| {
            let age = u16::try_from(t - shot.t).unwrap_or(SHOWN_MS);
            Line {
                points: vec![
                    [shot.from[0], shot.from[1], 0.0],
                    [shot.to[0], shot.to[1], 0.0],
                ],
                tone: Tone::Shot,
                dashed: false,
                arrow: false,
                width_px: 1.5,
                strength: Share::new(1.0 - f32::from(age) / f32::from(SHOWN_MS)),
                thing: None,
            }
        };
        self.0[from..to].iter().filter(passes).map(line).collect()
    }
}
