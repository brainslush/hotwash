//! What stands beside the map.

use hotwash_plugin_api::{Control, Fact, Opt};
use leptos::prelude::*;
use tss_ui::{
    Button, ButtonLook, ButtonSize, Checkbox, LinkButton, LinkLook, Select, SelectOption,
};

use super::AllRuns;
use crate::stage::State;
use crate::{Address, Look, MapNote, Problem};

#[component]
pub(super) fn Side(
    id: String,
    mission: String,
    world: String,
    state: State,
    /// What there is to choose, by the plugin's name.
    options: Vec<(&'static str, Vec<Opt>)>,
    panels: Vec<AnyView>,
    /// What is not shown at any time.
    off: Vec<Problem>,
) -> impl IntoView {
    let note = move || match state.note.get()? {
        MapNote::AsPlayed => None,
        MapNote::OtherVersion => Some("This map may differ from the one that was played on."),
        MapNote::NoMap => Some("There is no map of this terrain."),
    };
    let choose = options.into_iter().flat_map(|(plugin, options)| {
        let choice = move |option| choice(state, plugin, option);
        options.into_iter().map(choice)
    });
    let choose: Vec<AnyView> = choose.collect();
    let choose = (!choose.is_empty()).then(|| {
        view! {
            <section>
                <h2>"Show"</h2>
                {choose}
            </section>
        }
    });
    let tables = Address::Tables(id).path();
    let tables = move || format!("{tables}{}", state.query.get());
    let panels = panels
        .into_iter()
        .map(|panel| view! { <section>{panel}</section> });
    view! {
        <aside class="side" aria-label="Run">
            <section>
                <AllRuns/>
                <p class="mission">{mission}</p>
                <p class="hint">{world}</p>
                {move || note().map(|note| view! { <p class="hint">{note}</p> })}
                <Looks state/>
            </section>
            {choose}
            <Picked state/>
            {panels.collect_view()}
            <NotShown state off/>
            <section>
                {move || {
                    view! {
                        <LinkButton href=tables() look=LinkLook::Quiet>
                            "Tables"
                        </LinkButton>
                    }
                }}
            </section>
        </aside>
    }
}

#[component]
fn Looks(state: State) -> impl IntoView {
    let value = move || match state.look.get() {
        Look::Dark => "dark",
        Look::Game => "game",
    };
    let choose = move |value: String| {
        state.look.set(if value == "game" {
            Look::Game
        } else {
            Look::Dark
        });
    };
    view! {
        <Select
            label="Map colours"
            id="look"
            value=Signal::derive(move || value().to_owned())
            on_change=choose
        >
            <SelectOption value="dark">"Dark"</SelectOption>
            <SelectOption value="game">"Like in the game"</SelectOption>
        </Select>
    }
}

/// An option of a plugin.
fn choice(state: State, plugin: &'static str, option: Opt) -> AnyView {
    let choices = state.choices;
    let (label, id) = (option.label, format!("{plugin}.{}", option.key));
    let option = StoredValue::new(option);
    let value = move || choices.with(|all| option.with_value(|option| all.value(plugin, option)));
    let choose = move |value: &str| {
        choices.update(|all| option.with_value(|option| all.choose(plugin, option, value)));
    };
    match option.with_value(|option| option.control.clone()) {
        Control::Switch { .. } => view! {
            <Checkbox
                checked=Signal::derive(move || value() == "on")
                on_change=move |is_on: bool| choose(if is_on { "on" } else { "off" })
            >
                {label}
            </Checkbox>
        }
        .into_any(),
        Control::Choice { first, others } => {
            let values = std::iter::once(first).chain(others);
            let values = values.map(|one| {
                view! { <SelectOption value=one.value>{one.label}</SelectOption> }
            });
            view! {
                <Select
                    label=label
                    id=id
                    value=Signal::derive(value)
                    on_change=move |value: String| choose(&value)
                >
                    {values.collect_view()}
                </Select>
            }
            .into_any()
        }
    }
}

/// Labels and texts, a line for each.
#[component]
pub(super) fn Facts(facts: Vec<Fact>) -> impl IntoView {
    let fact = |Fact { label, text }: Fact| {
        view! {
            <dt>{label}</dt>
            <dd>{text}</dd>
        }
    };
    view! { <dl class="facts">{facts.into_iter().map(fact).collect_view()}</dl> }
}

/// What the plugins know about the picked thing.
#[component]
fn Picked(state: State) -> impl IntoView {
    let facts = move || {
        let facts = state.facts.get();
        if facts.is_empty() {
            view! { <p class="hint">"Nothing is known about it at this time."</p> }.into_any()
        } else {
            view! { <Facts facts/> }.into_any()
        }
    };
    let is_picked = Memo::new(move |_| !state.picked.get().is_empty());
    view! {
        <Show when=move || is_picked.get()>
            <section data-testid="picked">
                <h2>"Picked"</h2>
                {facts}
                <Button
                    look=ButtonLook::Quiet
                    size=ButtonSize::Compact
                    on_press=move || state.pick(None)
                >
                    "Let go"
                </Button>
            </section>
        </Show>
    }
}

/// What is missing, and why.
#[component]
fn NotShown(state: State, off: Vec<Problem>) -> impl IntoView {
    let line = |Problem { plugin, why }: Problem| {
        view! { <li><strong>{plugin}</strong> ": " {why}</li> }
    };
    move || {
        let mut all = off.clone();
        all.extend(state.problems.get());
        (!all.is_empty()).then(|| {
            view! {
                <section data-testid="not-shown">
                    <h2>"Not shown"</h2>
                    <ul>{all.into_iter().map(line).collect_view()}</ul>
                </section>
            }
        })
    }
}
