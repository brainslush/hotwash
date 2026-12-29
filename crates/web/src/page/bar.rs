//! The bar under the map: playing, the time and the timeline.

use hotwash_plugin_api::view_core::MissionTime;
use hotwash_plugin_api::{Mark, Side, Tone};
use leptos::prelude::*;
use leptos::{ev, html};
use tss_ui::{Button, ButtonLook, Select, SelectOption, Slider, SliderMark};

use super::NO_ANSWER;
use crate::api::now_ms;
use crate::stage::{State, Wait};
use crate::{clock, joined_marks, Player, Speed};

/// How far the arrows go.
pub(super) const STEP_MS: i64 = 5000;
/// The timeline moves by seconds: that is what the clock shows.
const SECOND_MS: f64 = 1000.0;
/// The slider's thumb: the marks have the width without it.
const THUMB_PX: f64 = 24.0;

const PLAY: &str = "M3 1l11 7-11 7z";
const PAUSE: &str = "M3 1h4v14H3zM9 1h4v14H9z";
const BACK: &str = "M8 1v14L0 8zM16 1v14L8 8z";
const FORTH: &str = "M8 1v14l8-7zM0 1v14l8-7z";

#[component]
pub(super) fn Bar(
    state: State,
    marks: Vec<Mark>,
    t0: MissionTime,
    end: MissionTime,
) -> impl IntoView {
    let label = move || {
        if state.is_playing.get() {
            "Pause"
        } else {
            "Play"
        }
    };
    let symbol = move || if state.is_playing.get() { PAUSE } else { PLAY };
    let speeds = Speed::ALL.map(|speed| {
        let times = speed.times();
        view! { <SelectOption value=times.to_string()>{format!("{times}×")}</SelectOption> }
    });
    let wait = move || match state.wait.get() {
        Wait::Nothing => "",
        Wait::Loading => "Loading",
        Wait::NoAnswer => NO_ANSWER,
    };
    view! {
        <div class="bar">
            <div class="bar-buttons">
                <Step state label="5 seconds back" symbol=BACK by_ms=-STEP_MS/>
                <Button
                    look=ButtonLook::Symbol
                    label=Signal::derive(move || label().to_owned())
                    on_press=move || state.act(Player::toggle)
                >
                    <Symbol path=Signal::derive(symbol)/>
                </Button>
                <Step state label="5 seconds forth" symbol=FORTH by_ms=STEP_MS/>
            </div>
            <span class="clock" data-testid="clock">
                {move || clock(state.t.get())}
                <span class="of">"/"</span>
                {clock(end)}
            </span>
            <Timeline state marks t0 end/>
            <Select
                label="Speed"
                value=Signal::derive(move || state.speed.get().times().to_string())
                on_change=move |times: String| {
                    if let Ok(speed) = times.parse() {
                        state.act(|player| player.set_speed(speed));
                    }
                }
            >
                {speeds.collect_view()}
            </Select>
            <span class="wait" role="status" data-testid="wait">
                {wait}
            </span>
        </div>
    }
}

#[component]
fn Step(state: State, label: &'static str, symbol: &'static str, by_ms: i64) -> impl IntoView {
    view! {
        <Button
            look=ButtonLook::Symbol
            label=label.to_owned()
            on_press=move || state.act(|player| player.by(by_ms))
        >
            <Symbol path=symbol/>
        </Button>
    }
}

#[component]
fn Symbol(#[prop(into)] path: Signal<&'static str>) -> impl IntoView {
    view! {
        <svg viewBox="0 0 16 16" aria-hidden="true">
            <path d=path></path>
        </svg>
    }
}

/// The timeline with the marks of all plugins.
#[component]
fn Timeline(state: State, marks: Vec<Mark>, t0: MissionTime, end: MissionTime) -> impl IntoView {
    let place = NodeRef::<html::Div>::new();
    let width_px = RwSignal::new(0.0);
    let measure = move || {
        if let Some(place) = place.get_untracked() {
            width_px.set(f64::from(place.offset_width()) - THUMB_PX);
        }
    };
    place.on_load(move |_| measure());
    let resized = window_event_listener(ev::resize, move |_| measure());
    on_cleanup(move || resized.remove());
    let marks = Memo::new(move |_| {
        let joined = joined_marks(&marks, t0, end, width_px.get());
        let mark = |(at, tone)| SliderMark {
            at,
            class: format!("mark {}", class(tone)),
        };
        joined.into_iter().map(mark).collect::<Vec<_>>()
    });
    // To the full second after the end, else the slider could not reach it. The time itself
    // stops at the end.
    let last = float(t0) + ((float(end) - float(t0)) / SECOND_MS).ceil() * SECOND_MS;
    let text = move || format!("{} of {}", clock(state.t.get()), clock(end));
    view! {
        <div class="timeline" node_ref=place>
            <Slider
                label="Time"
                min=float(t0)
                max=last
                step=SECOND_MS
                value=Signal::derive(move || float(state.t.get()))
                value_text=Signal::derive(text)
                marks=marks
                on_input=move |ms: f64| {
                    if let Some(to) = time(ms) {
                        state.act(|player| player.drag(now_ms(), to));
                    }
                }
                on_change=move |ms: f64| {
                    if let Some(to) = time(ms) {
                        state.act(|player| player.let_go(to));
                    }
                }
                testid="timeline"
            />
        </div>
    }
}

/// The class a mark gets its colour with.
fn class(tone: Tone) -> &'static str {
    match tone {
        Tone::Side(Side::West) => "west",
        Tone::Side(Side::East) => "east",
        Tone::Side(Side::Independent) => "independent",
        Tone::Side(Side::Civilian) => "civilian",
        Tone::Good => "good",
        Tone::Warning | Tone::Shot => "warning",
        Tone::Bad => "bad",
        Tone::Muted => "muted",
        Tone::Side(Side::Unknown) | Tone::Plain | Tone::Scale(_) | Tone::Marker(_) => "plain",
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a mission is no 285 000 years long"
)]
fn float(t: MissionTime) -> f64 {
    t.ms() as f64
}

#[expect(clippy::cast_possible_truncation, reason = "a time of the timeline")]
fn time(ms: f64) -> Option<MissionTime> {
    MissionTime::try_from(ms as i64).ok()
}
