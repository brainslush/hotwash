//! Looks into the tables of a run, those of plugins this build does not have included.

use arrow_array::RecordBatch;
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::api::{self, ApiError, Rows};
use crate::{RunDetails, TableInfo, TablePage};

/// What the inspector shows. The page keeps it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InspectorPlace {
    /// The table, if one is open.
    pub table: Option<String>,
    /// The minute of mission time; none is the first one of the recording.
    pub minute: Option<u32>,
    /// The page of rows, from 0.
    pub page: usize,
}

#[derive(Clone)]
enum Loaded {
    Nothing,
    Loading,
    Rows {
        rows: Vec<RecordBatch>,
        is_whole: bool,
    },
    Failed(ApiError),
}

/// Asks for a minute of a table, or for all of one without times.
async fn load(run: &RunDetails, table: &str, minute: u32) -> Loaded {
    let (rows, is_whole) = match api::table(run, table, Rows::Minute(minute), None).await {
        Err(ApiError::NoTime) => (api::table(run, table, Rows::Whole, None).await, true),
        rows => (rows, false),
    };
    match rows {
        Ok(rows) => Loaded::Rows { rows, is_whole },
        Err(why) => Loaded::Failed(why),
    }
}

/// The minute a time in ms is in.
pub(crate) fn minute_of(ms: i64) -> u32 {
    u32::try_from(ms / 60_000).unwrap_or(u32::MAX)
}

/// The tables of a run and the rows of one of them. `place` says what is shown; every wish to see
/// something else goes to `on_go`.
#[component]
pub fn Inspector(
    /// The run.
    run: RunDetails,
    /// What is shown.
    #[prop(into)]
    place: Signal<InspectorPlace>,
    /// Gets what is to be shown next.
    on_go: Callback<InspectorPlace>,
) -> impl IntoView {
    let (first, last) = (minute_of(run.t0().ms()), minute_of(run.end().ms()));

    let minute = Memo::new(move |_| place.with(|p| p.minute).unwrap_or(first));
    let table = Memo::new(move |_| place.with(|p| p.table.clone()));
    let page = Memo::new(move |_| place.with(|p| p.page));
    let loaded = RwSignal::new(Loaded::Nothing);
    let tries = RwSignal::new(0_u32);
    // Counts the requests: only the answer to the last one is wanted.
    let asked = StoredValue::new(0_u32);
    let run = StoredValue::new(run);
    Effect::new(move |_| {
        tries.track();
        let (table, minute) = (table.get(), minute.get());
        asked.update_value(|n| *n += 1);
        let Some(table) = table else {
            loaded.set(Loaded::Nothing);
            return;
        };
        loaded.set(Loaded::Loading);
        let (this, run) = (asked.get_value(), run.get_value());
        spawn_local(async move {
            let answer = load(&run, &table, minute).await;
            // None once the inspector is gone.
            if asked.try_get_value() == Some(this) {
                loaded.set(answer);
            }
        });
    });

    let open = move |name: String| {
        let minute = place.with_untracked(|p| p.minute);
        on_go.run(InspectorPlace {
            table: Some(name),
            minute,
            page: 0,
        });
    };
    let to_minute = move |minute: u32| {
        on_go.run(InspectorPlace {
            table: table.get_untracked(),
            minute: Some(minute.clamp(first, last)),
            page: 0,
        });
    };
    let to_page = move |page| {
        let place = place.get_untracked();
        on_go.run(InspectorPlace { page, ..place });
    };

    let body = move || match loaded.get() {
        Loaded::Nothing => view! { <p>"Choose a table."</p> }.into_any(),
        Loaded::Loading => view! { <p role="status">"Loading"</p> }.into_any(),
        Loaded::Failed(why) => view! {
            <p role="alert">{why.to_string()}</p>
            <button type="button" on:click=move |_| tries.update(|n| *n += 1)>
                "Try again"
            </button>
        }
        .into_any(),
        Loaded::Rows { rows, is_whole } => {
            view! { <Page rows is_whole page on_page=Callback::new(to_page) /> }.into_any()
        }
    };
    let has_minutes = move || {
        let is_whole = loaded.with(|l| matches!(l, Loaded::Rows { is_whole: true, .. }));
        table.with(Option::is_some) && !is_whole
    };
    view! {
        <div class="inspector">
            <List tables=run.with_value(|run| run.tables().to_vec()) table on_open=Callback::new(open) />
            <section aria-label="Rows">
                <Show when=has_minutes>
                    <Minutes minute first last on_go=Callback::new(to_minute) />
                </Show>
                {body}
            </section>
        </div>
    }
}

/// The tables by name.
#[component]
fn List(
    mut tables: Vec<TableInfo>,
    table: Memo<Option<String>>,
    on_open: Callback<String>,
) -> impl IntoView {
    tables.sort_by(|a, b| a.name.cmp(&b.name));
    let entry = move |info: TableInfo| {
        let rows = info.rows.map_or_else(
            || "made by the viewer".to_owned(),
            |rows| match rows {
                1 => "1 row".to_owned(),
                rows => format!("{rows} rows"),
            },
        );
        let (name, shown) = (info.name.clone(), info.name.clone());
        let is_open = move || table.with(|open| open.as_ref() == Some(&name));
        view! {
            <li>
                <button
                    type="button"
                    aria-current=move || is_open().then_some("true")
                    on:click=move |_| on_open.run(info.name.clone())
                >
                    {shown}
                    " "
                    <small>{rows}</small>
                </button>
            </li>
        }
    };
    view! {
        <nav aria-label="Tables">
            <ul>{tables.into_iter().map(entry).collect_view()}</ul>
        </nav>
    }
}

/// Chooses a minute.
#[component]
fn Minutes(minute: Memo<u32>, first: u32, last: u32, on_go: Callback<u32>) -> impl IntoView {
    let typed = move |event| {
        // What is no number goes back to the minute shown.
        let wanted = event_target_value(&event).parse();
        let wanted = wanted.unwrap_or_else(|_| minute.get_untracked());
        let wanted = wanted.clamp(first, last);
        event_target::<leptos::web_sys::HtmlInputElement>(&event).set_value(&wanted.to_string());
        on_go.run(wanted);
    };
    // Not in the markup: there a > ends the tag.
    let is_first = move || minute.get() <= first;
    let is_last = move || minute.get() >= last;
    view! {
        <p class="minutes">
            <button
                type="button"
                disabled=is_first
                on:click=move |_| on_go.run(minute.get_untracked().saturating_sub(1))
            >
                "Minute before"
            </button>
            <label>
                "Minute "
                <input
                    type="number"
                    min=first
                    max=last
                    prop:value=move || minute.get().to_string()
                    on:change=typed
                />
            </label>
            <button
                type="button"
                disabled=is_last
                on:click=move |_| on_go.run(minute.get_untracked().saturating_add(1))
            >
                "Next minute"
            </button>
        </p>
    }
}

/// One page of the rows that were loaded.
#[component]
fn Page(
    rows: Vec<RecordBatch>,
    is_whole: bool,
    page: Memo<usize>,
    on_page: Callback<usize>,
) -> impl IntoView {
    move || {
        let shown = TablePage::new(&rows, page.get());
        if shown.all_rows() == 0 {
            let none = if is_whole {
                "No rows."
            } else {
                "No rows in this minute."
            };
            return view! { <p>{none}</p> }.into_any();
        }
        let (at, pages, all) = (shown.page(), shown.pages(), shown.all_rows());
        let (is_first, is_last) = (at == 0, at + 1 >= pages);
        let head = shown.columns().iter();
        let head = head.map(|name| view! { <th scope="col">{name.clone()}</th> });
        let row = |row: &Vec<Option<String>>| {
            let cells = row.iter().map(|cell| view! { <td>{cell.clone()}</td> });
            view! { <tr>{cells.collect_view()}</tr> }
        };
        view! {
            <p class="pages">
                <button
                    type="button"
                    disabled=is_first
                    on:click=move |_| on_page.run(at.saturating_sub(1))
                >
                    "Page before"
                </button>
                {format!(" Page {} of {pages}, {all} rows ", at + 1)}
                <button
                    type="button"
                    disabled=is_last
                    on:click=move |_| on_page.run(at + 1)
                >
                    "Next page"
                </button>
            </p>
            <table>
                <thead>
                    <tr>{head.collect_view()}</tr>
                </thead>
                <tbody>{shown.rows().iter().map(row).collect_view()}</tbody>
            </table>
        }
        .into_any()
    }
}
