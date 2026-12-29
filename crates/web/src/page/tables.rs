//! The tables of a run.

use leptos::prelude::*;
use leptos::task::spawn_local;
use tss_ui::{LinkButton, LinkLook, Panel};

use super::{tells, Failure, Loading};
use crate::api::{self, patiently, ApiError};
use crate::inspector::minute_of;
use crate::{Address, Inspector, InspectorPlace, Link, RunDetails};

/// `search` is the moment of the map, which the way back leads to.
pub(super) fn page(id: String, search: &str) -> impl IntoView {
    let run = RwSignal::new(None::<Result<RunDetails, ApiError>>);
    let is_waiting = RwSignal::new(false);
    let back = format!("{}{search}", Address::Run(id.clone()).path());
    let minute = Link::parse(search).t.map(|t| minute_of(t.ms()));
    spawn_local(async move {
        let answer = patiently(|| api::details(&id), tells(is_waiting)).await;
        run.set(Some(answer));
    });
    let place = RwSignal::new(InspectorPlace {
        minute,
        ..InspectorPlace::default()
    });
    move || match run.get() {
        None => view! { <Loading text="Loading the run" is_waiting/> }.into_any(),
        Some(Err(why)) => view! { <Failure text=why.to_string()/> }.into_any(),
        Some(Ok(run)) => {
            document().set_title(&format!("Tables of {} – Hotwash", run.mission()));
            let to_map = view! {
                <LinkButton href=back.clone() look=LinkLook::Quiet>
                    "Back to the map"
                </LinkButton>
            };
            view! {
                <main class="tables">
                    <Panel title=format!("Tables of {}", run.mission()) right=Some(to_map.into_any())>
                        <Inspector run place on_go=Callback::new(move |to| place.set(to))/>
                    </Panel>
                </main>
            }
            .into_any()
        }
    }
}
