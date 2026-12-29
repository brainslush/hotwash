//! The runs.

use js_sys::{Date, Object, Reflect};
use leptos::prelude::*;
use leptos::task::spawn_local;
use tss_ui::{Cell, CellPlace, HeadCell, Panel, Row, RowHead, RowList};

use super::{tells, Failure, Loading};
use crate::api::{self, patiently, ApiError};
use crate::{clock, Address, RunSummary};

pub(super) fn page() -> impl IntoView {
    let runs = RwSignal::new(None::<Result<Vec<RunSummary>, ApiError>>);
    let is_waiting = RwSignal::new(false);
    spawn_local(async move {
        let answer = patiently(api::runs, tells(is_waiting)).await;
        runs.set(Some(answer));
    });
    move || match runs.get() {
        None => view! { <Loading text="Loading the runs" is_waiting/> }.into_any(),
        Some(Err(why)) => view! { <Failure text=why.to_string()/> }.into_any(),
        Some(Ok(runs)) => view! { <List runs/> }.into_any(),
    }
}

#[component]
fn List(runs: Vec<RunSummary>) -> impl IntoView {
    let body = if runs.is_empty() {
        view! { <p>"There are no finished runs yet."</p> }.into_any()
    } else {
        view! {
            <RowList class="runs">
                <RowHead>
                    <HeadCell>"Mission"</HeadCell>
                    <HeadCell place=CellPlace::Meta>"Map"</HeadCell>
                    <HeadCell place=CellPlace::Meta>"Start"</HeadCell>
                    <HeadCell place=CellPlace::Meta>"Length"</HeadCell>
                </RowHead>
                {runs.iter().map(row).collect_view()}
            </RowList>
        }
        .into_any()
    };
    view! {
        <main class="main">
            <Panel title="Runs">{body}</Panel>
        </main>
    }
}

fn row(run: &RunSummary) -> impl IntoView {
    let href = Address::Run(run.run().to_owned()).path();
    let mission = run.mission().to_owned();
    let (world, start) = (run.world().to_owned(), here(run.started_utc()));
    let length = clock(run.length());
    view! {
        <Row>
            <Cell title=mission.clone()>
                <a href=href>{mission}</a>
            </Cell>
            <Cell place=CellPlace::Meta>{world}</Cell>
            <Cell place=CellPlace::Meta>{start}</Cell>
            <Cell place=CellPlace::Meta>{length}</Cell>
        </Row>
    }
}

/// A time in the person's own time zone; as the server wrote it if it is none.
fn here(utc: &str) -> String {
    let date = Date::new(&utc.into());
    if date.get_time().is_nan() {
        return utc.to_owned();
    }
    let style = Object::new();
    for (key, value) in [("dateStyle", "medium"), ("timeStyle", "short")] {
        // Fails only for objects that are frozen.
        let _ = Reflect::set(&style, &key.into(), &value.into());
    }
    date.to_locale_string("en-GB", &style).into()
}
