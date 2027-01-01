//! What ACE adds to a run on the map: who is unconscious, and what happened to a man. See
//! `AGENTS.md`.

mod out;
#[cfg(target_arch = "wasm32")]
mod panel;
mod patients;
mod rows;
mod scene;
mod story;
mod symbols;
mod words;

use hotwash_plugin_api::view_core::{MissionTime, SampleGap};
use hotwash_plugin_api::{
    Control, Load, Mark, Men, Need, Opt, Plugin, Read, Scene, SymbolShape, TableError, Tables, Tone,
};

use patients::Patients;
pub use story::{Line, Story};

const fn whole(table: &'static str) -> Read {
    Read {
        table,
        major: 1,
        min_minor: 0,
        need: Need::Must,
        load: Load::Whole,
    }
}

/// A table that the plugin's first version did not have.
const fn since_1_1(table: &'static str) -> Read {
    Read {
        min_minor: 1,
        need: Need::May,
        ..whole(table)
    }
}

/// The plugin of the ACE tables.
#[derive(Debug, Default, Clone, Copy)]
pub struct Ace;

impl Plugin for Ace {
    fn name(&self) -> &'static str {
        "ace"
    }

    fn reads(&self) -> &'static [Read] {
        const READS: &[Read] = &[
            whole("ace.uncon"),
            whole("ace.wound"),
            whole("ace.death"),
            since_1_1("ace.treat"),
            since_1_1("ace.body"),
            since_1_1("ace.vitals"),
            whole("core.kill"),
            Men::READS[0],
            Men::READS[1],
        ];
        READS
    }

    fn symbols(&self) -> &'static [SymbolShape] {
        symbols::ALL
    }

    fn scene(&self, tables: &Tables, _: SampleGap) -> Result<Box<dyn Scene>, TableError> {
        Ok(Box::new(Patients::of(tables)?))
    }

    fn options(&self, _: &Tables) -> Vec<Opt> {
        vec![Opt {
            key: scene::SIGNS,
            label: "Medical signs",
            control: Control::Switch { on: true },
        }]
    }

    /// When a player goes down. With all the AI men nobody would find them.
    fn marks(&self, whole: &Tables) -> Result<Vec<Mark>, TableError> {
        let (men, patients) = (Men::of(whole)?, Patients::of(whole)?);
        let mut marks = Vec::new();
        for (man, times) in patients.out.all() {
            let times = times.iter();
            let times = times.filter_map(|(from, _)| MissionTime::try_from(*from).ok());
            let times = times.filter(|t| men.player(man, *t).is_some());
            marks.extend(times.map(|t| Mark {
                t,
                tone: Tone::Warning,
            }));
        }
        marks.sort_by_key(|mark| mark.t);
        Ok(marks)
    }

    #[cfg(target_arch = "wasm32")]
    fn panel(
        &self,
        whole: &Tables,
        view: hotwash_plugin_api::View,
    ) -> Result<Option<leptos::prelude::AnyView>, TableError> {
        Ok(Some(panel::panel(Story::of(whole)?, view)))
    }
}
