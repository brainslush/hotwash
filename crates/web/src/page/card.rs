//! The short card beside the mouse.

use leptos::prelude::*;

use super::side::Facts;
use crate::stage::{Card, State};

/// Between the mouse and the card, in pixels.
const ASIDE_PX: f64 = 12.0;

/// Tells who or what the thing is that the mouse rests on. A click still goes to the map.
#[component]
pub(super) fn ThingCard(state: State) -> impl IntoView {
    move || {
        state.card.get().map(
            |Card {
                 at,
                 is_beyond,
                 facts,
             }| {
                // Towards the middle of the map, where half of it is free.
                let along = |axis: usize, near: &str, far: &str| {
                    let at = at[axis];
                    if is_beyond[axis] {
                        format!("{far}:calc(100% - {}px)", at - ASIDE_PX)
                    } else {
                        format!("{near}:{}px", at + ASIDE_PX)
                    }
                };
                let style = [along(0, "left", "right"), along(1, "top", "bottom")].join(";");
                view! {
                    <div class="card" data-testid="card" style=style>
                        <Facts facts/>
                    </div>
                }
            },
        )
    }
}
