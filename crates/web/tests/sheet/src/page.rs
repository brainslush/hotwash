//! The page: `/?look=dark|game&map=round|wide|none&at=<east>,<north>,<metres wide>&things=no`.
//! `/?run=...` is in `run`, `/?tables=...` in `tables`. It writes what was clicked, the progress and what went wrong below the map.

use std::cell::RefCell;
use std::rc::Rc;

use hotwash_plugin_api::view_core::MissionTime;
use hotwash_plugin_api::{Now, Scene, Settings, SymbolBook, ThingId};
use hotwash_web::{Camera, Event, Ground, Look, MapNote, Names, NoWebGl2, Part, Picture, Render};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::spawn_local;
use web_sys::{HtmlElement, UrlSearchParams};

use crate::scene::Sheet;

pub const LOST: &str = "The browser took the map away. Reload the page.";
pub const NO_WEBGL2: &str = "This browser cannot draw the map: no WebGL2.";

/// What is marked as picked at the start: the first man.
const FIRST: ThingId = ThingId::Man(0);

pub fn element(id: &str) -> Option<HtmlElement> {
    let document = web_sys::window()?.document()?;
    document.get_element_by_id(id)?.dyn_into().ok()
}

pub fn say(id: &str, text: &str) {
    if let Some(element) = element(id) {
        if element.text_content().as_deref() != Some(text) {
            element.set_text_content(Some(text));
        }
    }
}

pub fn asked(name: &str) -> Option<String> {
    let search = web_sys::window()?.location().search().ok()?;
    UrlSearchParams::new_with_str(&search).ok()?.get(name)
}

pub fn camera() -> Option<Camera> {
    let at = asked("at")?;
    let numbers: Vec<f64> = at.split(',').filter_map(|n| n.parse().ok()).collect();
    let [east, north, wide_m] = numbers[..] else {
        return None;
    };
    Some(Camera {
        middle: [east, north],
        wide_m,
    })
}

pub fn look() -> Look {
    match asked("look").as_deref() {
        Some("game") => Look::Game,
        _ => Look::Dark,
    }
}

pub fn start() {
    console_error_panic_hook::set_once();
    if let Some(run) = asked("run") {
        spawn_local(crate::run::start(run));
    } else if let Some(run) = asked("tables") {
        spawn_local(crate::tables::start(run));
    } else {
        sheet();
    }
}

/// The picture sheet itself.
fn sheet() {
    let picked = Rc::new(RefCell::new(vec![FIRST]));
    let of_events = picked.clone();
    let on = move |event| match event {
        Event::Clicked(thing) => {
            *of_events.borrow_mut() = thing.into_iter().collect();
            say(
                "clicked",
                &thing.map_or("nothing".into(), |t| format!("{t:?}")),
            );
        }
        Event::Lost => say("message", LOST),
        Event::Moved(_) | Event::Rested(_) => {}
    };
    let (Some(parent), Ok(start)) = (element("map"), MissionTime::try_from(0)) else {
        return;
    };
    let render = match Render::new(&parent, on) {
        Ok(render) => render,
        Err(NoWebGl2) => return say("message", NO_WEBGL2),
    };
    let look = look();
    spawn_local(async move {
        let map = asked("map").unwrap_or_else(|| "round".into());
        let ground = match Ground::open(&map, None).await {
            Ok((ground, note)) => {
                say(
                    "note",
                    match note {
                        MapNote::NoMap => "no map",
                        MapNote::AsPlayed => "as played",
                        MapNote::OtherVersion => "may differ",
                    },
                );
                ground
            }
            Err(e) => return say("message", &e.to_string()),
        };
        let sheet = Camera {
            middle: [1200.0; 2],
            wide_m: 1500.0,
        };
        render.look_at(camera().unwrap_or(sheet));
        let (book, _) = SymbolBook::new(&[&Sheet]);
        render.set_symbols(&book);
        let scene = (asked("things").as_deref() != Some("no")).then_some(Sheet);
        let mut names = Names::default();
        frames(move || {
            ground.frame(&render, look, true);
            let progress = ground.progress();
            let progress = progress.map(|(here, all)| format!("loading {here} of {all}"));
            let missing = match ground.missing() {
                0 => "complete".into(),
                some => format!("{some} missing"),
            };
            say("progress", &progress.unwrap_or(missing));
            #[expect(clippy::cast_possible_truncation, reason = "a zoom")]
            let zoom = render.camera().metres_per_pixel(render.screen()) as f32;
            let settings = Settings::default();
            let picked = picked.borrow();
            let now = Now::new(start, zoom, &picked, &settings);
            let part = |scene: &Sheet| Part {
                plugin: "sheet",
                layers: scene.layers(&now),
                changes: scene.changes(&now),
            };
            let parts = scene.iter().map(part).collect();
            let mut picture = Picture::join(parts, &book, now.picked());
            names.step(zoom, &ground.places(), &mut picture);
            render.draw(picture);
        });
    });
}

/// A function that hands itself to the browser again.
type Again = Rc<RefCell<Option<Closure<dyn FnMut()>>>>;

/// Calls for every picture, for as long as the page is open.
pub fn frames(mut each: impl FnMut() + 'static) {
    fn next(call: &Closure<dyn FnMut()>) {
        if let Some(window) = web_sys::window() {
            // Fails only for something that cannot be called.
            let _ = window.request_animation_frame(call.as_ref().unchecked_ref());
        }
    }
    let call = Again::default();
    let again = call.clone();
    *call.borrow_mut() = Some(Closure::new(move || {
        each();
        if let Some(call) = &*again.borrow() {
            next(call);
        }
    }));
    if let Some(call) = &*call.borrow() {
        next(call);
    };
}
