//! The keys of a run: space plays and pauses, the arrows go five seconds, Escape closes the panel.

use std::cell::Cell;
use std::rc::Rc;

use leptos::ev::{Event, KeyboardEvent};
use leptos::prelude::*;
use wasm_bindgen::convert::FromWasmAbi;
use wasm_bindgen::prelude::*;
use web_sys::{Element, HtmlElement, HtmlSelectElement};

use super::bar::STEP_MS;
use crate::stage::State;

/// Where a person types or chooses, so that no key is ours.
const TYPING: &str = "input:not([type=range], [type=checkbox]), textarea, select";
/// What space presses by itself.
const PRESSED: &str = "button, a, summary, input[type=checkbox]";

/// Listens for as long as the page is open, before the map does: it would move with the arrows.
pub(super) fn listen(state: State, is_open: RwSignal<bool>) {
    let on_key = move |event: KeyboardEvent| {
        if event.ctrl_key() || event.alt_key() || event.meta_key() {
            return;
        }
        let target = event
            .target()
            .and_then(|target| target.dyn_into::<Element>().ok());
        let is_in = |what: &str| {
            let found = target
                .as_ref()
                .and_then(|target| target.closest(what).ok()?);
            found.is_some()
        };
        if is_in(TYPING) {
            return;
        }
        match &*event.key() {
            " " if is_in(PRESSED) => return,
            // Held down it would play and pause in turn.
            " " if event.repeat() => {}
            " " => state.act(crate::Player::toggle),
            "ArrowLeft" => state.act(|player| player.by(-STEP_MS)),
            "ArrowRight" => state.act(|player| player.by(STEP_MS)),
            "Escape" if is_open.get_untracked() => {
                is_open.set(false);
                let button = document().query_selector("[data-testid=open-panel]");
                let button = button
                    .ok()
                    .flatten()
                    .and_then(|b| b.dyn_into::<HtmlElement>().ok());
                if let Some(button) = button {
                    // Fails only for what cannot have the focus.
                    let _ = button.focus();
                }
            }
            _ => return,
        }
        event.prevent_default();
        event.stop_propagation();
    };
    listen_to("keydown", on_key);
    leave_lists();
}

/// Takes the focus from a list after a choice with the mouse or a finger: else the next key would
/// choose again. Somebody who chooses with the keyboard goes on from there.
fn leave_lists() {
    let is_pointer = Rc::new(Cell::new(false));
    let (down, key) = (is_pointer.clone(), is_pointer.clone());
    listen_to("pointerdown", move |_: Event| down.set(true));
    listen_to("keydown", move |_: Event| key.set(false));
    listen_to("change", move |event: Event| {
        let list = event
            .target()
            .and_then(|target| target.dyn_into::<HtmlSelectElement>().ok());
        if let Some(list) = list.filter(|_| is_pointer.get()) {
            // Fails only for what cannot have the focus.
            let _ = list.blur();
        }
    });
}

fn listen_to<E: FromWasmAbi + 'static>(what: &str, tell: impl Fn(E) + 'static) {
    let tell = Closure::<dyn Fn(E)>::new(tell);
    let listener = tell.as_ref().unchecked_ref();
    // Fails only for a wrong name.
    let _ = window().add_event_listener_with_callback_and_bool(what, listener, true);
    tell.forget();
}
