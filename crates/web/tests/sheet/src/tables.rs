//! The table inspector: `/?tables=<run>`.

use hotwash_web::{Inspector, InspectorPlace};
use leptos::mount::mount_to;
use leptos::prelude::*;

use crate::page::{element, say};

pub async fn start(run: String) {
    let run = match hotwash_web::details(&run).await {
        Ok(run) => run,
        Err(e) => return say("message", &e.to_string()),
    };
    let Some(parent) = element("map") else { return };
    // The whole page is the inspector's.
    parent.set_id("tables");
    let shown = move || {
        let place = RwSignal::new(InspectorPlace::default());
        view! { <Inspector run place on_go=Callback::new(move |to| place.set(to)) /> }
    };
    mount_to(parent, shown).forget();
}
