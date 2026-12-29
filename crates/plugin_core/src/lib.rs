//! The core tables of a run on the map: men, vehicles, groups, the fallen, shots and markers.
//! See `AGENTS.md`.

mod about;
#[cfg(not(target_arch = "wasm32"))]
mod derive;
mod fallen;
mod kills;
mod markers;
mod options;
#[cfg(target_arch = "wasm32")]
mod panel;
mod roster;
mod samples;
mod scene;
mod shots;

#[cfg(not(target_arch = "wasm32"))]
use hotwash_plugin_api::arrow_array::RecordBatch;
use hotwash_plugin_api::view_core::SampleGap;
#[cfg(not(target_arch = "wasm32"))]
use hotwash_plugin_api::{DeriveError, RunRead};
use hotwash_plugin_api::{Lead, Load, Mark, Need, Opt, Plugin, Read, Scene, TableError, Tables};

pub use kills::{Kill, Kills};
use scene::CoreScene;

/// Where every man and vehicle was when he was killed or it was destroyed, worked out from the
/// samples: `t`, `id`, `vehicle`, `man`, `x`, `y`, `h`.
const FALLEN: &str = "core.fallen";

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
            read("core.unit", Load::Whole),
            read("core.group", Load::Whole),
            read("core.vehicle", Load::Whole),
            read("core.member", Load::Whole),
            read("core.player", Load::Whole),
            read("core.kill", Load::Whole),
            read("core.marker", Load::Whole),
            read(FALLEN, Load::Whole),
        ];
        READS
    }

    fn derived(&self) -> &'static [&'static str] {
        &[FALLEN]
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
        if table == FALLEN {
            derive::fallen(run)
        } else {
            Err(DeriveError::Unknown {
                table: table.to_owned(),
            })
        }
    }
}
