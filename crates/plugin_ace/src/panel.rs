//! What happened to the picked man.

use hotwash_plugin_api::view_core::MissionTime;
use hotwash_plugin_api::{ThingId, View};
use leptos::prelude::*;

use crate::scene::clock;
use crate::{Line, Story};

/// So long before a line its button goes, in ms.
const BEFORE_MS: i64 = 5000;

/// How the picked man is, and a button for each of the last things that happened to him. It goes to
/// shortly before them and leaves him picked.
pub(crate) fn panel(story: Story, view: View) -> AnyView {
    let has_treatment = story.has_treatment();
    let story = StoredValue::new(story);
    let man = Memo::new(move |_| match view.picked().get()[..] {
        [ThingId::Man(man)] => Some(man),
        _ => None,
    });
    let of_man = move |man: u32| {
        let now = Memo::new(move |_| story.with_value(|all| all.now(man, view.t().get())));
        let vitals = Memo::new(move |_| story.with_value(|all| all.vitals(man, view.t().get())));
        let lines = Memo::new(move |_| {
            let mut lines = story.with_value(|all| all.lines(man, view.t().get()));
            // A line is its own key below.
            lines.dedup();
            lines
        });
        view! {
            <p>{move || format!("Now: {}", now.get())}</p>
            {move || vitals.get().map(|vitals| view! { <p>{vitals}</p> })}
            <Show when=move || !has_treatment>
                <p>"Treatment was not recorded in this run."</p>
            </Show>
            <Show
                when=move || lines.with(|lines| !lines.is_empty())
                fallback=|| view! { <p>"Nothing happened to him yet."</p> }
            >
                <ol>
                    <For
                        each=move || lines.get()
                        key=|line| (line.t, line.text.clone(), line.by.clone())
                        children=move |line| button(line, view)
                    />
                </ol>
            </Show>
        }
    };
    view! {
        <div class="medical" data-testid="medical">
            <h2>"Medical"</h2>
            {move || match man.get() {
                Some(man) => of_man(man).into_any(),
                None => view! { <p>"Pick one man to see what happened to him."</p> }.into_any(),
            }}
        </div>
    }
    .into_any()
}

fn button(line: Line, view: View) -> impl IntoView {
    let Line { t, text, by } = line;
    // Never below 0, so it is a time.
    let before = MissionTime::try_from((t.ms() - BEFORE_MS).max(0)).unwrap_or(t);
    let by = by.map(|by| view! { " "<span class="by">{by}</span> });
    view! {
        <li>
            <button type="button" on:click=move |_| view.go(before)>
                {format!("{} {text}", clock(t.ms()))}
                {by}
            </button>
        </li>
    }
}
