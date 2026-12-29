//! The last kills, to jump to.

use hotwash_plugin_api::View;
use leptos::prelude::*;

use crate::{Kill, Kills};

/// The most kills listed.
const LISTED: usize = 20;

/// `mm:ss`, and from one hour on `h:mm:ss`.
fn clock(ms: i64) -> String {
    let (minutes, seconds) = (ms / 60_000, ms / 1000 % 60);
    match minutes / 60 {
        0 => format!("{minutes:02}:{seconds:02}"),
        hours => format!("{hours}:{:02}:{seconds:02}", minutes % 60),
    }
}

/// A button for each of the last kills before the shown time. It goes to shortly before the kill
/// and picks the victim.
pub(crate) fn panel(kills: Kills, view: View) -> AnyView {
    let last = Memo::new(move |_| {
        let last = kills.last_before(view.t().get(), LISTED);
        last.into_iter().cloned().collect::<Vec<Kill>>()
    });
    let line = move |kill: Kill| {
        let text = format!("{} {}", clock(kill.t.ms()), kill.text);
        let press = move |_| {
            view.go(kill.five_seconds_before());
            view.pick(Some(kill.victim));
        };
        view! { <li><button type="button" on:click=press>{text}</button></li> }
    };
    view! {
        <h2>"Kills"</h2>
        <Show
            when=move || last.with(|last| !last.is_empty())
            fallback=|| view! { <p>"Nobody has been killed yet."</p> }
        >
            <ol class="kills">
                <For each=move || last.get() key=|kill| (kill.t, kill.victim) children=line />
            </ol>
        </Show>
    }
    .into_any()
}
