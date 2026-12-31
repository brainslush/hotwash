//! A run on its map.

use std::rc::Rc;

use hotwash_plugin_api::{Mark, Plugin, SymbolBook, View};
use leptos::html;
use leptos::prelude::*;
use leptos::task::spawn_local;
use tss_ui::{Button, ButtonLook, ButtonSize};

use super::bar::Bar;
use super::card::ThingCard;
use super::side::Side;
use super::{keys, tells, Failure, Loading, NO_ANSWER};
use crate::run_data::{Plugins, RunData};
use crate::stage::{Options, Stage, State};
use crate::{ApiError, Choices, Link, Player, Problem, Wait};

/// A run that is open.
struct Opened {
    data: Rc<RunData>,
    book: SymbolBook,
    link: Link,
    /// Why some of the build's plugins or symbols are not shown.
    off: Vec<Problem>,
}

pub(super) fn page(id: String, plugins: Plugins, link: Link) -> impl IntoView {
    let opened = RwSignal::new_local(None::<Result<Rc<Opened>, ApiError>>);
    let is_waiting = RwSignal::new(false);
    spawn_local(async move {
        let run = RunData::open(&id, plugins.clone(), tells(is_waiting)).await;
        let open = |data: RunData| {
            let all: Vec<&dyn Plugin> = plugins.iter().map(AsRef::as_ref).collect();
            let (book, wrong) = SymbolBook::new(&all);
            let off = data
                .off()
                .iter()
                .map(|(plugin, why)| (*plugin, why.clone()));
            let wrong = wrong
                .into_iter()
                .map(|(plugin, why)| (plugin, why.to_string()));
            let off = off.chain(wrong);
            Rc::new(Opened {
                off: off.map(|(plugin, why)| Problem { plugin, why }).collect(),
                data: Rc::new(data),
                book,
                link,
            })
        };
        opened.set(Some(run.map(open)));
    });
    move || match opened.get() {
        None => view! { <Loading text="Loading the run" is_waiting/> }.into_any(),
        Some(Err(why)) => view! { <Failure text=why.to_string()/> }.into_any(),
        Some(Ok(opened)) => run(&opened).into_any(),
    }
}

/// The map with what is around it.
fn run(opened: &Opened) -> impl IntoView {
    let data = &opened.data;
    let details = data.details();
    document().set_title(&format!("{} – Hotwash", details.mission()));

    let mut off = opened.off.clone();
    let on = || {
        data.on()
            .map(|(place, whole)| (place, data.plugin(place), whole))
    };
    let options: Options = on()
        .map(|(place, plugin, whole)| (place, plugin.options(whole)))
        .collect();
    let named: Vec<_> = options
        .iter()
        .map(|(place, options)| (data.plugin(*place).name(), &options[..]))
        .collect();
    let choices = opened.link.choices.known(&named);
    let start = opened.link.t.unwrap_or(details.t0());
    let player = Player::new(details.t0(), details.end(), start);
    let state = State::new(player, &opened.link, choices);

    let mut marks: Vec<Mark> = Vec::new();
    let mut panels = Vec::new();
    for ((_, plugin, whole), (_, options)) in on().zip(&options) {
        let mut failed = |why: hotwash_plugin_api::TableError| {
            off.push(Problem {
                plugin: plugin.name(),
                why: why.to_string(),
            });
        };
        match plugin.marks(whole) {
            Ok(some) => marks.extend(some),
            Err(why) => failed(why),
        }
        let (name, options) = (plugin.name(), options.clone());
        let settings = move |choices: &Choices| choices.settings(name, &options);
        let view = View::new(
            state.t.into(),
            Signal::derive(move || state.choices.with(&settings)),
            state.picked.into(),
            Callback::new(move |to| state.go(to)),
            Callback::new(move |thing| state.pick(thing)),
        );
        match plugin.panel(whole, view) {
            Ok(panel) => panels.extend(panel),
            Err(why) => failed(why),
        }
    }

    let named = options
        .iter()
        .map(|(place, options)| (data.plugin(*place).name(), options.clone()));
    let side = view! { <Side id=details.run().to_owned() mission=details.mission().to_owned() world=details.world().to_owned() state options=named.collect() panels off/> };
    let bar = view! { <Bar state marks t0=details.t0() end=details.end()/> };
    let place = NodeRef::<html::Div>::new();
    let (data, book, camera) = (data.clone(), opened.book.clone(), opened.link.camera);
    place.on_load(move |place| {
        Stage::start(state, data, options, book, camera, place.into());
    });
    let is_open = RwSignal::new(false);
    keys::listen(state, is_open);
    view! {
        <main class="run" class:open=is_open>
            <h1 class="visually-hidden">{details.mission().to_owned()}</h1>
            <div class="map">
                <div class="map-place" node_ref=place></div>
                <ThingCard state/>
                <div class="over-map">
                    <span class="opener">
                        <Button
                            look=ButtonLook::Quiet
                            size=ButtonSize::Compact
                            expanded=is_open
                            on_press=move || is_open.update(|is_open| *is_open = !*is_open)
                            testid="open-panel"
                        >
                            "Panel"
                        </Button>
                    </span>
                    <div class="messages">
                        <RunState state/>
                        <MapState state/>
                    </div>
                </div>
            </div>
            {side}
            {bar}
        </main>
    }
}

/// Whether the shown time waits for its tables. Over the map, where it moves nothing.
#[component]
fn RunState(state: State) -> impl IntoView {
    let text = move || match state.wait.get() {
        Wait::Nothing => "",
        Wait::Loading => "Loading",
        Wait::NoAnswer => NO_ANSWER,
    };
    let is_trouble = move || state.wait.get() == Wait::NoAnswer;
    view! {
        <p class="message" class:trouble=is_trouble role="status" data-testid="wait">
            {text}
        </p>
    }
}

/// How far the map is, or why there is none.
#[component]
fn MapState(state: State) -> impl IntoView {
    let text = move || {
        let trouble = state.trouble.get().map(str::to_owned);
        trouble.or_else(|| {
            let (here, all) = state.progress.get()?;
            Some(format!("Loading map {here} of {all}"))
        })
    };
    let is_trouble = move || state.trouble.get().is_some();
    view! {
        <p class="message" class:trouble=is_trouble role="status" data-testid="map-state">
            {text}
        </p>
    }
}
