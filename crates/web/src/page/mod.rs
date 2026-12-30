//! The viewer's pages.

mod bar;
mod card;
mod keys;
mod list;
mod run;
mod side;
mod tables;

use hotwash_plugin_api::Plugin;
use leptos::mount::mount_to_body;
use leptos::prelude::*;
use tss_ui::{FormError, LinkButton, LinkLook, Panel};

use crate::run_data::Plugins;
use crate::{Address, ApiError, Link};

const NO_ANSWER: &str = "The server does not answer. Trying again.";

/// Shows the page that the address names. `index.html` may hold an element `boot` that is shown
/// until then.
pub fn start(plugins: Vec<Box<dyn Plugin>>) {
    let plugins: Plugins = plugins.into();
    let location = window().location();
    let address = Address::parse(&location.pathname().unwrap_or_default());
    let search = location.search().unwrap_or_default();
    if let Some(boot) = document().get_element_by_id("boot") {
        boot.remove();
    }
    mount_to_body(move || match address {
        Address::List => list::page().into_any(),
        Address::Run(id) => run::page(id, plugins, Link::parse(&search)).into_any(),
        Address::Tables(id) => tables::page(id, &search).into_any(),
        Address::Unknown => view! { <Failure text="There is no such page."/> }.into_any(),
    });
}

/// A page that only says why there is nothing.
#[component]
fn Failure(#[prop(into)] text: String) -> impl IntoView {
    view! {
        <main class="main">
            <Panel title="Hotwash">
                <FormError testid="failure" text/>
                <p>
                    <AllRuns/>
                </p>
            </Panel>
        </main>
    }
}

#[component]
fn AllRuns() -> impl IntoView {
    view! {
        <LinkButton href=Address::List.path() look=LinkLook::Quiet>
            "All runs"
        </LinkButton>
    }
}

/// Shown while there is nothing else yet; `is_waiting` says whether the server does not answer.
#[component]
fn Loading(text: &'static str, is_waiting: RwSignal<bool>) -> impl IntoView {
    let text = move || if is_waiting.get() { NO_ANSWER } else { text };
    view! {
        <p class="loading" role="status">
            {text}
        </p>
    }
}

/// Sets whether the server does not answer, for `patiently`.
fn tells(is_waiting: RwSignal<bool>) -> impl Fn(Option<ApiError>) {
    move |why| is_waiting.set(why.is_some())
}
