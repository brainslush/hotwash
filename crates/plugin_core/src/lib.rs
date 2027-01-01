//! The core tables of a run on the map: men, vehicles, groups, the fallen, shots and markers.
//! See `AGENTS.md`.

mod about;
mod clock;
mod cluster;
#[cfg(not(target_arch = "wasm32"))]
mod derive;
mod driver;
mod fallen;
mod hits;
mod kills;
mod markers;
mod options;
#[cfg(target_arch = "wasm32")]
mod panel;
mod past;
mod roster;
mod samples;
mod scene;
mod shots;
#[cfg(not(target_arch = "wasm32"))]
mod together;
mod trails;
#[cfg(not(target_arch = "wasm32"))]
mod way;

#[cfg(not(target_arch = "wasm32"))]
use hotwash_plugin_api::arrow_array::RecordBatch;
use hotwash_plugin_api::view_core::SampleGap;
#[cfg(not(target_arch = "wasm32"))]
use hotwash_plugin_api::{DeriveError, RunRead};
use hotwash_plugin_api::{
    Lead, Load, Mark, Men, Need, Opt, Plugin, Read, Scene, TableError, Tables,
};

pub use kills::{Kill, Kills};
use scene::CoreScene;

/// Where every man and vehicle was when he was killed or it was destroyed, worked out from the
/// samples: `t`, `id`, `vehicle`, `man`, `x`, `y`, `h`.
const FALLEN: &str = "core.fallen";

/// Who drove each vehicle last, worked out from the crews: `t`, `veh`, `man`, a row whenever that
/// changes.
const DRIVER: &str = "core.driver";

/// Where every living man and vehicle was at each mark, worked out from the samples: `t`, `id`,
/// `vehicle`, `x`, `y`, and `joined`: whether the way from the mark before is unbroken.
const WAY: &str = "core.way";
/// Who stands together at each mark, worked out from the samples: `t`, `id`, and for each zoom step the
/// marker a living man on foot is in, which has the number of its lowest man.
const TOGETHER: &str = "core.together";
/// The zoom steps: their column, and the most metres in a pixel each is for.
const STEPS: [(&str, f32); 6] = [
    ("m4", 4.0),
    ("m8", 8.0),
    ("m16", 16.0),
    ("m32", 32.0),
    ("m64", 64.0),
    ("m128", 128.0),
];
/// The marks are the whole multiples of this. Between two of them the page draws as little as
/// possible again.
const MARK_MS: i64 = 10_000;
/// How far back a trail goes from far.
const WAY_MS: u32 = 300_000;

/// The plugin of the core tables.
#[derive(Debug, Default, Clone, Copy)]
pub struct Core;

const fn read(table: &'static str, load: Load) -> Read {
    Read {
        table,
        major: 1,
        min_minor: 0,
        need: Need::Must,
        load,
    }
}

impl Plugin for Core {
    fn name(&self) -> &'static str {
        "core"
    }

    fn reads(&self) -> &'static [Read] {
        const READS: &[Read] = &[
            read("core.s", Load::Window(Lead::SampleGap)),
            read("core.vs", Load::Window(Lead::SampleGap)),
            Read {
                // Most of a minute's rows: the men show before they are here.
                need: Need::May,
                ..read("core.shot", Load::Window(Lead::Ms(shots::SHOWN_MS as u32)))
            },
            Read {
                need: Need::May,
                ..read("core.hit", Load::Window(Lead::Ms(hits::TOLD_MS as u32)))
            },
            Read {
                need: Need::May,
                ..read(WAY, Load::Window(Lead::Ms(WAY_MS)))
            },
            Read {
                need: Need::May,
                ..read(TOGETHER, Load::Window(Lead::Ms(WAY_MS)))
            },
            read("core.group", Load::Whole),
            read("core.vehicle", Load::Whole),
            read("core.member", Load::Whole),
            Men::READS[0],
            Men::READS[1],
            read("core.kill", Load::Whole),
            read("core.marker", Load::Whole),
            read(FALLEN, Load::Whole),
            read(DRIVER, Load::Whole),
        ];
        READS
    }

    fn derived(&self) -> &'static [&'static str] {
        &[FALLEN, DRIVER, WAY, TOGETHER]
    }

    fn options(&self, whole: &Tables) -> Vec<Opt> {
        options::all(whole)
    }

    fn scene(&self, tables: &Tables, gap: SampleGap) -> Result<Box<dyn Scene>, TableError> {
        Ok(Box::new(CoreScene::of(tables, gap)?))
    }

    fn marks(&self, whole: &Tables) -> Result<Vec<Mark>, TableError> {
        let mark = |kill: &Kill| Mark {
            t: kill.t,
            tone: kill.tone,
        };
        Ok(Kills::of(whole)?.all().iter().map(mark).collect())
    }

    #[cfg(target_arch = "wasm32")]
    fn panel(
        &self,
        whole: &Tables,
        view: hotwash_plugin_api::View,
    ) -> Result<Option<leptos::prelude::AnyView>, TableError> {
        Ok(Some(panel::panel(Kills::of(whole)?, view)))
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn derive(&self, table: &str, run: &dyn RunRead) -> Result<RecordBatch, DeriveError> {
        match table {
            FALLEN => derive::fallen(run),
            DRIVER => derive::drivers(run),
            WAY => way::way(run),
            TOGETHER => together::together(run),
            _ => Err(DeriveError::Unknown {
                table: table.to_owned(),
            }),
        }
    }
}
