//! The loop that runs once per picture. Only here time passes, tables are asked for and the map is
//! drawn; the page reads what it is told ([`State`]) and asks for changes.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

use hotwash_plugin_api::view_core::MissionTime;
use hotwash_plugin_api::{Fact, Now, Opt, Scene, Settings, SymbolBook, ThingId};
use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::JsValue;
use web_sys::HtmlElement;

use crate::api::{now_ms, sleep};
use crate::ground::GroundError;
use crate::run_data::{RunData, Scenes};
use crate::wanted::wait_ms;
use crate::{
    Camera, Choices, Event, Glide, Ground, Link, Look, MapNote, Names, Part, Picture, PlaceName,
    Player, Problem, Render, Speed,
};

/// How often the page is told what changes by itself. More often nobody reads it.
const TELL_MS: f64 = 200.0;
/// How often the address may change. Browsers refuse more than a few a second.
const WRITE_MS: f64 = 700.0;
/// Over how many pictures the loop measures itself.
const MEASURED: usize = 60;
/// A step in time over this many ms between two pictures is a jump, after which nothing slides.
const JUMP_MS: i64 = 15_000;
/// What is shown where there is neither a map nor anybody.
const NOWHERE: Camera = Camera {
    middle: [0.0; 2],
    wide_m: 10_000.0,
};

const NO_WEBGL2: &str = "This browser cannot draw the map (WebGL2 is missing).";
const LOST: &str = "The browser stopped drawing. Reload the page.";
const MAP_WAITS: &str = "The map does not load. Trying again.";
const MAP_WRONG: &str = "The map cannot be read.";

/// Whether the shown time waits for something.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Wait {
    /// Everything for it is here.
    #[default]
    Nothing,
    /// Its tables are on their way.
    Loading,
    /// They did not come and are asked for again.
    NoAnswer,
}

/// How many pieces of the map are here, and how many the view needs.
type Progress = Option<(usize, usize)>;

/// What the page shows and may change.
#[derive(Clone, Copy)]
pub(crate) struct State {
    player: StoredValue<Player>,
    /// Something changed that a person waits to see.
    hurry: StoredValue<bool>,
    pub(crate) t: RwSignal<MissionTime>,
    pub(crate) is_playing: RwSignal<bool>,
    pub(crate) speed: RwSignal<Speed>,
    pub(crate) wait: RwSignal<Wait>,
    pub(crate) picked: RwSignal<Vec<ThingId>>,
    pub(crate) facts: RwSignal<Vec<Fact>>,
    /// The thing the mouse rests on, and where.
    rested: StoredValue<Option<(ThingId, [f64; 2])>>,
    pub(crate) card: RwSignal<Option<Card>>,
    pub(crate) choices: RwSignal<Choices>,
    pub(crate) look: RwSignal<Look>,
    /// What is missing in the last picture.
    pub(crate) problems: RwSignal<Vec<Problem>>,
    pub(crate) progress: RwSignal<Progress>,
    pub(crate) note: RwSignal<Option<MapNote>>,
    /// Why there is no map, or not yet.
    pub(crate) trouble: RwSignal<Option<&'static str>>,
    /// The query of the address, for links to the same moment.
    pub(crate) query: RwSignal<String>,
}

impl State {
    /// At the moment of a link, with those of its choices that the run has.
    pub(crate) fn new(player: Player, link: &Link, choices: Choices) -> Self {
        Self {
            hurry: StoredValue::new(true),
            t: RwSignal::new(player.shown()),
            is_playing: RwSignal::new(player.is_playing()),
            speed: RwSignal::new(player.speed()),
            player: StoredValue::new(player),
            wait: RwSignal::new(Wait::Loading),
            picked: RwSignal::new(link.pick.clone()),
            facts: RwSignal::default(),
            rested: StoredValue::new(None),
            card: RwSignal::new(None),
            choices: RwSignal::new(choices),
            look: RwSignal::new(link.look),
            problems: RwSignal::default(),
            progress: RwSignal::default(),
            note: RwSignal::new(None),
            trouble: RwSignal::new(None),
            query: RwSignal::new(link.query()),
        }
    }

    /// Asks something of the time and shows at once what came of it.
    pub(crate) fn act(self, what: impl FnOnce(&mut Player)) {
        self.player.update_value(what);
        self.hurry.set_value(true);
        self.tell_time();
    }

    /// Goes to a time.
    pub(crate) fn go(self, to: MissionTime) {
        self.act(|player| player.go(to));
    }

    /// Picks a thing, or nothing.
    pub(crate) fn pick(self, thing: Option<ThingId>) {
        put(self.picked, thing.into_iter().collect());
        self.hurry.set_value(true);
    }

    /// The mouse came to rest on a thing, or moved on.
    fn rest(self, on: Option<(ThingId, [f64; 2])>) {
        self.rested.set_value(on);
        if on.is_none() {
            put(self.card, None);
        }
        self.hurry.set_value(true);
    }

    fn tell_time(self) {
        let read = |player: &Player| (player.shown(), player.is_playing(), player.speed());
        let (t, is_playing, speed) = self.player.with_value(read);
        put(self.t, t);
        put(self.is_playing, is_playing);
        put(self.speed, speed);
    }
}

/// What is told about the thing the mouse rests on.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Card {
    /// Where the mouse is, in pixels from the left and top of the map.
    pub(crate) at: [f64; 2],
    /// Whether that is in the right and in the lower half of the map.
    pub(crate) is_beyond: [bool; 2],
    pub(crate) facts: Vec<Fact>,
}

/// Sets a state only if it changes, so that nothing is drawn again for nothing.
fn put<T: PartialEq + Send + Sync + 'static>(state: RwSignal<T>, value: T) {
    if state.with_untracked(|old| *old != value) {
        state.set(value);
    }
}

/// Whether the map stands where it should.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum View {
    /// It was not placed yet.
    None,
    /// It shows all there is until there are men, or the person moves it.
    Waiting,
    /// The link, the men or the person placed it.
    Placed,
}

/// What a picture was made of: the same again needs no new one.
struct Drawn {
    scenes: Rc<Scenes>,
    t: MissionTime,
    metres_per_pixel: f32,
    picked: Vec<ThingId>,
    choices: Choices,
    places: Rc<[PlaceName]>,
}

/// What a person can choose of each plugin that is on.
pub(crate) type Options = Vec<(usize, Vec<Opt>)>;

/// All that a picture needs.
pub(crate) struct Stage {
    state: State,
    data: Rc<RunData>,
    options: Options,
    book: SymbolBook,
    /// Where the map is drawn.
    place: HtmlElement,
    /// None without WebGL2, and once the browser took the drawing away.
    render: RefCell<Option<Render>>,
    is_lost: Rc<Cell<bool>>,
    ground: RefCell<Option<Ground>>,
    /// The camera of the link, until the map stands somewhere.
    asked: Cell<Option<Camera>>,
    view: Rc<Cell<View>>,
    /// Whether the last picture had its tables: only then time passes.
    is_loaded: Cell<bool>,
    drawn: RefCell<Option<Drawn>>,
    glide: RefCell<Glide>,
    names: RefCell<Names>,
    /// The men of each marker of the last picture.
    markers: RefCell<BTreeMap<ThingId, Arc<[u32]>>>,
    /// The person's system asks for less motion.
    is_still: bool,
    problems: RefCell<Vec<Problem>>,
    told_ms: Cell<f64>,
    wrote_ms: Cell<f64>,
    took_ms: RefCell<Vec<f64>>,
}

impl Stage {
    /// Starts drawing a run into an element, for as long as the page is open.
    pub(crate) fn start(
        state: State,
        data: Rc<RunData>,
        options: Options,
        book: SymbolBook,
        camera: Option<Camera>,
        place: HtmlElement,
    ) {
        let is_lost = Rc::new(Cell::new(false));
        let lost = is_lost.clone();
        let view = camera.map_or(View::None, |_| View::Placed);
        let view = Rc::new(Cell::new(view));
        let moved = view.clone();
        let render = Render::new(&place, move |event| match event {
            Event::Clicked(thing) => state.pick(thing),
            Event::Rested(on) => state.rest(on),
            Event::Lost => lost.set(true),
            Event::Moved(_) => moved.set(View::Placed),
        });
        let render = render.ok();
        match &render {
            Some(render) => {
                render.set_look(state.look.get_untracked());
                render.set_symbols(&book);
                if let Some(camera) = camera {
                    render.look_at(camera);
                }
            }
            None => state.trouble.set(Some(NO_WEBGL2)),
        }
        let has_map = render.is_some();
        let this = Rc::new(Self {
            state,
            data,
            options,
            book,
            place,
            render: RefCell::new(render),
            is_lost,
            ground: RefCell::default(),
            asked: Cell::new(camera),
            view,
            is_loaded: Cell::new(false),
            drawn: RefCell::default(),
            glide: RefCell::default(),
            names: RefCell::default(),
            markers: RefCell::default(),
            is_still: is_still(),
            problems: RefCell::default(),
            told_ms: Cell::new(f64::NEG_INFINITY),
            wrote_ms: Cell::new(now_ms()),
            took_ms: RefCell::default(),
        });
        if has_map {
            spawn_local(this.clone().open_ground());
        }
        frames(this);
    }

    /// Asks for the map, for as long as it takes.
    async fn open_ground(self: Rc<Self>) {
        let run = self.data.details();
        let mut failures = 0_u16;
        loop {
            match Ground::open(run.world(), run.world_version()).await {
                Ok((ground, note)) => {
                    *self.ground.borrow_mut() = Some(ground);
                    self.state.note.set(Some(note));
                    self.trouble(None);
                    return;
                }
                Err(GroundError::Details) => return self.trouble(Some(MAP_WRONG)),
                Err(_) => self.trouble(Some(MAP_WAITS)),
            }
            sleep(wait_ms(failures)).await;
            failures = failures.saturating_add(1);
        }
    }

    /// Says what is wrong with the map, unless there is none any more.
    fn trouble(&self, what: Option<&'static str>) {
        if self.render.borrow().is_some() {
            put(self.state.trouble, what);
        }
    }

    fn frame(&self) {
        let began = now_ms();
        let is_loaded = self.is_loaded.get();
        let player = self.state.player;
        player.update_value(|player| player.tick(began, is_loaded));
        let (t, speed) = player.with_value(|player| (player.t(), player.speed()));
        let (scenes, is_whole) = self.data.frame(began, t, speed);
        self.is_loaded.set(is_whole);
        if self.is_lost.replace(false) {
            self.trouble(Some(LOST));
            self.state.rest(None);
            self.state.progress.set(None);
            self.render.take();
            self.ground.take();
        }
        if let Some(scenes) = &scenes {
            self.draw(scenes, t);
        }
        if let (Some(render), Some(ground)) = (&*self.render.borrow(), &*self.ground.borrow()) {
            if self.view.get() != View::None {
                ground.frame(render, self.state.look.get_untracked(), is_whole);
            }
        }
        self.tell(began, t, scenes.as_deref());
        self.write_link(began, t);
        self.measure(now_ms() - began);
    }

    fn draw(&self, scenes: &Rc<Scenes>, t: MissionTime) {
        let render = self.render.borrow();
        let state = self.state;
        let metres_per_pixel = self.metres_per_pixel();
        self.settle_pick(scenes, t, metres_per_pixel);
        let picked = state.picked.get_untracked();
        let ground = self.ground.borrow();
        let places = ground.as_ref().map_or_default(Ground::places);
        // An empty list may be another one each time.
        let is_same_places = |old: &Rc<[PlaceName]>| {
            Rc::ptr_eq(old, &places) || (old.is_empty() && places.is_empty())
        };
        let is_same = |drawn: &Drawn| {
            Rc::ptr_eq(&drawn.scenes, scenes)
                && is_same_places(&drawn.places)
                && (drawn.t, &drawn.picked) == (t, &picked)
                && drawn.metres_per_pixel.to_bits() == metres_per_pixel.to_bits()
                && state
                    .choices
                    .with_untracked(|choices| *choices == drawn.choices)
        };
        let mut glide = self.glide.borrow_mut();
        if !glide.is_running() && self.drawn.borrow().as_ref().is_some_and(is_same) {
            return;
        }
        let last = self.drawn.borrow().as_ref().map(|drawn| drawn.t.ms());
        let is_jump = last.is_none_or(|last| (t.ms() - last).abs() > JUMP_MS);
        let less = scenes.less.iter().map(|(plugin, why)| Problem {
            plugin: self.data.plugin(*plugin).name(),
            why: why.clone(),
        });
        let mut problems: Vec<Problem> = less.collect();
        let mut parts = Vec::new();
        for (plugin, scene) in &scenes.made {
            let name = self.data.plugin(*plugin).name();
            match scene {
                Ok(scene) => {
                    let settings = self.settings(*plugin);
                    let now = Now::new(t, metres_per_pixel, &picked, &settings);
                    parts.push(Part {
                        plugin: name,
                        layers: scene.layers(&now),
                        changes: scene.changes(&now),
                    });
                }
                Err(why) => problems.push(Problem {
                    plugin: name,
                    why: why.clone(),
                }),
            }
        }
        let mut picture = Picture::join(parts, &self.book, &picked);
        self.follow_rest(&picture);
        let mut names = self.names.borrow_mut();
        names.step(metres_per_pixel, &places, &mut picture);
        glide.step(
            now_ms(),
            is_jump || self.is_still,
            metres_per_pixel,
            &mut picture,
        );
        problems.extend_from_slice(picture.problems());
        *self.problems.borrow_mut() = problems;
        *self.drawn.borrow_mut() = Some(Drawn {
            scenes: scenes.clone(),
            t,
            metres_per_pixel,
            picked,
            choices: state.choices.get_untracked(),
            places,
        });
        if let Some(render) = &*render {
            self.first_view(render, &picture);
            let labels = picture.spots().iter().flatten().count();
            let names = format!("{labels} {}", picture.places().len());
            render.draw(picture);
            // Fail only for a wrong name.
            let _ = self.place.set_attribute("data-names", &names);
            let _ = self.place.set_attribute("data-shows", &t.ms().to_string());
        }
    }

    /// Keeps the card with what the mouse rests on, or lets it go when that is not there any more.
    fn follow_rest(&self, picture: &Picture) {
        let before = self.markers.replace(picture.markers().collect());
        let rested = self.state.rested;
        let Some((thing, at)) = rested.with_value(|rested| *rested) else {
            return;
        };
        let men = before.get(&thing).map_or(&[][..], |men| men);
        match picture.follow(thing, men) {
            Some(thing) => rested.set_value(Some((thing, at))),
            None => self.state.rest(None),
        }
    }

    /// Puts what a click on a cluster picks in its place, also for one of an old link. While no
    /// plugin knows it, it stays.
    fn settle_pick(&self, scenes: &Scenes, t: MissionTime, metres_per_pixel: f32) {
        let picked = self.state.picked.get_untracked();
        let [thing @ ThingId::Cluster(_)] = picked[..] else {
            return;
        };
        for (plugin, scene) in &scenes.made {
            let Ok(scene) = scene else { continue };
            let settings = self.settings(*plugin);
            let now = Now::new(t, metres_per_pixel, &picked, &settings);
            let picks = scene.picks(&now, thing);
            if !picks.is_empty() && picks != picked {
                put(self.state.picked, picks);
                return;
            }
        }
    }

    /// Places the map around the men of the first picture that has any, if neither the link nor the
    /// person did. A run starts a moment before anybody is seen: until then it shows all of the map.
    fn first_view(&self, render: &Render, picture: &Picture) {
        let screen = render.screen();
        if self.view.get() == View::Placed || screen.width < 1.0 || screen.height < 1.0 {
            return;
        }
        if let Some(camera) = picture.around_men(screen) {
            render.look_at(camera);
            self.view.set(View::Placed);
        } else if self.view.get() == View::None {
            let Some(ground) = &*self.ground.borrow() else {
                // It is not known yet whether there is a map.
                *self.drawn.borrow_mut() = None;
                return;
            };
            render.look_at(ground.whole().unwrap_or(NOWHERE));
            self.view.set(View::Waiting);
        }
    }

    #[expect(clippy::cast_possible_truncation, reason = "a zoom")]
    fn metres_per_pixel(&self) -> f32 {
        let render = self.render.borrow();
        let zoom = |render: &Render| render.camera().metres_per_pixel(render.screen()) as f32;
        render.as_ref().map_or(1.0, zoom)
    }

    fn settings(&self, plugin: usize) -> Settings {
        let options = self.options.iter().find(|(place, _)| *place == plugin);
        let options = options.map_or(&[][..], |(_, options)| options);
        let name = self.data.plugin(plugin).name();
        let choices = self.state.choices;
        choices.with_untracked(|choices| choices.settings(name, options))
    }

    fn tell(&self, now_ms: f64, t: MissionTime, scenes: Option<&Scenes>) {
        let state = self.state;
        let is_hurry = state.hurry.with_value(|hurry| *hurry);
        if !is_hurry && now_ms - self.told_ms.get() < TELL_MS {
            return;
        }
        state.hurry.set_value(false);
        self.told_ms.set(now_ms);
        state.tell_time();
        put(
            state.wait,
            match self.is_loaded.get() {
                true => Wait::Nothing,
                false if self.data.trouble() => Wait::NoAnswer,
                false => Wait::Loading,
            },
        );
        if let Some(scenes) = scenes {
            put(state.facts, self.facts(t, scenes));
            put(state.card, self.card(t, scenes));
            put(state.problems, self.problems.borrow().clone());
        }
        let ground = self.ground.borrow();
        put(state.progress, ground.as_ref().and_then(Ground::progress));
    }

    fn facts(&self, t: MissionTime, scenes: &Scenes) -> Vec<Fact> {
        self.ask_all(t, scenes, |scene, now| scene.about(now))
    }

    fn card(&self, t: MissionTime, scenes: &Scenes) -> Option<Card> {
        let (thing, at) = self.state.rested.with_value(|rested| *rested)?;
        let facts = self.ask_all(t, scenes, |scene, now| scene.brief(now, thing));
        let screen = self.render.borrow().as_ref()?.screen();
        let card = Card {
            at,
            is_beyond: [at[0] > screen.width / 2.0, at[1] > screen.height / 2.0],
            facts,
        };
        (!card.facts.is_empty()).then_some(card)
    }

    /// What all plugins say, below each other.
    fn ask_all(
        &self,
        t: MissionTime,
        scenes: &Scenes,
        ask: impl Fn(&dyn Scene, &Now<'_>) -> Vec<Fact>,
    ) -> Vec<Fact> {
        let picked = self.state.picked.get_untracked();
        let mut facts = Vec::new();
        for (plugin, scene) in &scenes.made {
            if let Ok(scene) = scene {
                let settings = self.settings(*plugin);
                let now = Now::new(t, self.metres_per_pixel(), &picked, &settings);
                facts.extend(ask(&**scene, &now));
            }
        }
        facts
    }

    /// Keeps the address at the shown moment, in place of the old one: the button for the page
    /// before leaves the run.
    fn write_link(&self, now_ms: f64, t: MissionTime) {
        if now_ms - self.wrote_ms.get() < WRITE_MS {
            return;
        }
        self.wrote_ms.set(now_ms);
        let state = self.state;
        if self.view.get() == View::Placed {
            if let Some(render) = &*self.render.borrow() {
                self.asked.set(Some(render.camera()));
            }
        }
        let link = Link {
            t: Some(t),
            camera: self.asked.get(),
            look: state.look.get_untracked(),
            pick: state.picked.get_untracked(),
            choices: state.choices.get_untracked(),
        };
        let query = link.query();
        if state.query.with_untracked(|old| *old == query) {
            return;
        }
        let path = window().location().pathname().unwrap_or_default();
        let address = format!("{path}{query}");
        if let Ok(history) = window().history() {
            // Refused at worst, when the browser has had too many: the next one comes soon.
            let _ = history.replace_state_with_url(&JsValue::NULL, "", Some(&address));
        }
        state.query.set(query);
    }

    /// Writes the median and the longest time the loop itself took to the map's element.
    fn measure(&self, took_ms: f64) {
        let mut all = self.took_ms.borrow_mut();
        all.push(took_ms);
        if all.len() < MEASURED {
            return;
        }
        all.sort_unstable_by(f64::total_cmp);
        let took = format!("{:.1} {:.1}", all[MEASURED / 2], all[MEASURED - 1]);
        all.clear();
        // Fails only for a wrong name.
        let _ = self.place.set_attribute("data-took", &took);
    }
}

fn frames(stage: Rc<Stage>) {
    request_animation_frame(move || {
        stage.frame();
        frames(stage);
    });
}

fn is_still() -> bool {
    let query = window().match_media("(prefers-reduced-motion: reduce)");
    query.ok().flatten().is_some_and(|query| query.matches())
}
