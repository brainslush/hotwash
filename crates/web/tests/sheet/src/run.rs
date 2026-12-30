//! A run at one moment:
//! `/?run=<run>&t=<seconds>&o.<plugin>.<option>=<value>&look=dark|game&at=...`. What the plugins
//! say is written beside the map. Playing it and loading it by the minute belong to the page.

use hotwash_plugin_ace::Ace;
use hotwash_plugin_api::view_core::{MissionTime, SampleGap};
use hotwash_plugin_api::{
    activate, Load, Now, Plugin, Read, RunTables, Scene, Settings, SymbolBook, Tables, ThingId,
    View,
};
use hotwash_plugin_core::Core;
use hotwash_web::{
    ApiError, Event, Ground, Names, NoWebGl2, Part, Picture, Render, Rows, RunDetails,
};
use leptos::mount::mount_to;
use leptos::prelude::*;

use crate::page::{asked, camera, element, frames, look, say, LOST, NO_WEBGL2};

/// A plugin that is on, and what it reads.
type On = (&'static dyn Plugin, Vec<Read>);

/// The build's plugins.
const PLUGINS: [&dyn Plugin; 2] = [&Core, &Ace];

/// A plugin that is on for the run.
struct Active {
    plugin: &'static dyn Plugin,
    scene: Box<dyn Scene>,
    settings: Settings,
}

pub async fn start(run: String) {
    // Beside the map from the start: a map that gets narrower later keeps its scale.
    say("panel", "The run");
    let run = match hotwash_web::details(&run).await {
        Ok(run) => run,
        Err(e) => return say("message", &e.to_string()),
    };
    let seconds: i64 = asked("t").and_then(|t| t.parse().ok()).unwrap_or(0);
    let Ok(moment) = MissionTime::try_from(seconds * 1000) else {
        return say("message", "no such time");
    };
    let ground = match Ground::open(run.world(), run.world_version()).await {
        Ok((ground, _)) => ground,
        Err(e) => return say("message", &e.to_string()),
    };
    let (on, mut off) = reads(&run);
    let tables = match load(&run, &on, moment).await {
        Ok(tables) => tables,
        Err(e) => return say("message", &e.to_string()),
    };
    let mut active = Vec::new();
    for (plugin, _) in on {
        match scene(plugin, &tables, run.gap()) {
            Ok(scene) => active.push(scene),
            Err(e) => off.push(format!("{}: {e}", plugin.name())),
        }
    }
    let Some(beside) = element("panel") else {
        return;
    };
    let shown = move || beside_the_map(ground, &tables, active, moment, &off.join("; "));
    mount_to(beside, shown).forget();
}

/// The plugins that are on with what they read, and why the others are off.
fn reads(run: &RunDetails) -> (Vec<On>, Vec<String>) {
    let files = run.tables().iter().filter(|table| !table.derived);
    let files = files.map(|table| table.name.clone());
    let recorded = RunTables::new(files, run.plugins());
    let (mut on, mut off) = (Vec::new(), Vec::new());
    for plugin in PLUGINS {
        match activate(plugin, &recorded) {
            Ok(reads) => on.push((plugin, reads)),
            Err(why) => off.push(format!("{}: {why}", plugin.name())),
        }
    }
    (on, off)
}

/// All rows of the tables; of one that is too large those of the moment's minute and the one
/// before.
async fn load(run: &RunDetails, on: &[On], moment: MissionTime) -> Result<Tables, ApiError> {
    let mut tables = Tables::default();
    for read in on.iter().flat_map(|(_, reads)| reads) {
        let mut rows = hotwash_web::table(run, read.table, Rows::Whole, None).await;
        if rows == Err(ApiError::TooLarge) && matches!(read.load, Load::Window(_)) {
            let minute = u32::try_from(moment.ms() / 60_000).unwrap_or(0);
            let mut some = Vec::new();
            for minute in minute.saturating_sub(1)..=minute {
                some.extend(hotwash_web::table(run, read.table, Rows::Minute(minute), None).await?);
            }
            rows = Ok(some);
        }
        tables.insert(read.table.to_owned(), rows?);
    }
    Ok(tables)
}

fn scene(
    plugin: &'static dyn Plugin,
    tables: &Tables,
    gap: SampleGap,
) -> Result<Active, hotwash_plugin_api::TableError> {
    let options = plugin.options(tables);
    let chosen = options.iter().filter_map(|option| {
        let value = asked(&format!("o.{}.{}", plugin.name(), option.key))?;
        Some((option.key, value))
    });
    let chosen: Vec<(&str, String)> = chosen.collect();
    let chosen = chosen.iter().map(|(key, value)| (*key, value.as_str()));
    Ok(Active {
        plugin,
        scene: plugin.scene(tables, gap)?,
        settings: Settings::new(&options, chosen),
    })
}

/// Starts drawing. What it gives stands beside the map.
fn beside_the_map(
    ground: Ground,
    tables: &Tables,
    active: Vec<Active>,
    moment: MissionTime,
    off: &str,
) -> impl IntoView {
    let t = RwSignal::new(moment);
    let picked = RwSignal::new(Vec::<ThingId>::new());
    let mut problems = Vec::new();
    let mut marks = 0;
    let mut panels = Vec::new();
    for Active {
        plugin, settings, ..
    } in &active
    {
        let view = View::new(
            t.into(),
            Signal::stored(settings.clone()),
            picked.into(),
            Callback::new(move |to| t.set(to)),
            Callback::new(move |thing: Option<ThingId>| picked.set(thing.into_iter().collect())),
        );
        let mut note = |e| problems.push(format!("{}: {e}", plugin.name()));
        match plugin.marks(tables) {
            Ok(some) => marks += some.len(),
            Err(e) => note(e),
        }
        match plugin.panel(tables, view) {
            Ok(panel) => panels.extend(panel),
            Err(e) => note(e),
        }
    }
    draw(ground, active, t, picked);
    let shown_pick = move || {
        let all: Vec<String> = picked
            .get()
            .iter()
            .map(|thing| format!("{thing:?}"))
            .collect();
        if all.is_empty() {
            "nothing".to_owned()
        } else {
            all.join(", ")
        }
    };
    view! {
        <p id="moment">{move || format!("{} s", t.get().ms() / 1000)}</p>
        <p id="picked">{shown_pick}</p>
        <p id="facts"></p>
        <p id="marks">{format!("{marks} marks")}</p>
        <p id="off">{off.to_owned()}</p>
        <p id="problems">{problems.join("; ")}</p>
        <p id="undrawn"></p>
        <p id="took"></p>
        {panels}
    }
}

fn draw(
    ground: Ground,
    active: Vec<Active>,
    t: RwSignal<MissionTime>,
    picked: RwSignal<Vec<ThingId>>,
) {
    let on = move |event| match event {
        Event::Clicked(thing) => picked.set(thing.into_iter().collect()),
        Event::Lost => say("message", LOST),
        Event::Moved(_) | Event::Rested(_) => {}
    };
    let Some(parent) = element("map") else { return };
    let render = match Render::new(&parent, on) {
        Ok(render) => render,
        Err(NoWebGl2) => return say("message", NO_WEBGL2),
    };
    if let Some(camera) = camera().or(ground.whole()) {
        render.look_at(camera);
    }
    let (book, _) = SymbolBook::new(&PLUGINS);
    render.set_symbols(&book);
    let look = look();
    let mut times = Vec::new();
    let mut names = Names::default();
    frames(move || {
        ground.frame(&render, look, true);
        let is_loading = ground.progress().is_some() || ground.missing() > 0;
        say("progress", if is_loading { "loading" } else { "complete" });
        #[expect(clippy::cast_possible_truncation, reason = "a zoom")]
        let zoom = render.camera().metres_per_pixel(render.screen()) as f32;
        let t = t.get_untracked();
        if let [thing @ ThingId::Cluster(_)] = picked.get_untracked()[..] {
            let of = active
                .iter()
                .map(|a| a.scene.picks(&Now::new(t, zoom, &[], &a.settings), thing));
            let of = of
                .into_iter()
                .find(|picks| !picks.is_empty() && *picks != [thing]);
            if let Some(picks) = of {
                picked.set(picks);
            }
        }
        let picked = picked.get_untracked();

        let start = now_ms();
        let part = |a: &Active| {
            let now = Now::new(t, zoom, &picked, &a.settings);
            Part {
                plugin: a.plugin.name(),
                layers: a.scene.layers(&now),
                changes: a.scene.changes(&now),
            }
        };
        let mut picture = Picture::join(active.iter().map(part).collect(), &book, &picked);
        names.step(zoom, &ground.places(), &mut picture);
        times.push(now_ms() - start);

        let undrawn = picture.problems().iter();
        let undrawn: Vec<String> = undrawn
            .map(|p| format!("{}: {}", p.plugin, p.why))
            .collect();
        say("undrawn", &undrawn.join("; "));
        render.draw(picture);
        let facts = active.iter().flat_map(|a| {
            let now = Now::new(t, zoom, &picked, &a.settings);
            a.scene.about(&now)
        });
        let facts: Vec<String> = facts.map(|f| format!("{}: {}", f.label, f.text)).collect();
        say("facts", &facts.join("; "));
        if times.len() == 60 {
            times.sort_by(f64::total_cmp);
            say(
                "took",
                &format!("{:.2} ms, at most {:.2}", times[30], times[59]),
            );
            times.clear();
        }
    });
}

fn now_ms() -> f64 {
    let clock = web_sys::window().and_then(|window| window.performance());
    clock.map_or(0.0, |clock| clock.now())
}
