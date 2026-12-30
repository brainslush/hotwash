//! Loads the map of a terrain piece by piece and hands it to the renderer.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use gloo_net::http::{Request, Response};
use serde::Deserialize;
use wasm_bindgen_futures::spawn_local;
use web_sys::AbortController;

use crate::api::now_ms;
use crate::render::Render;
use crate::{
    choose, contour_step, contours, exact_rocks, paint, Camera, Contours, Grid, Look, MapNote,
    PieceHeights, PieceId, PlaceName, Screen, Shapes, Wanted,
};

/// How much of the map is kept beside what is in view.
const KEPT_BYTES: usize = 200 << 20;
/// The memory of a painted piece.
const PICTURE_BYTES: usize = 256 * 256 * 4;

/// Why the map cannot be shown.
#[derive(Debug, thiserror::Error)]
pub enum GroundError {
    /// The server was not reached, or its reply could not be read.
    #[error("the server does not answer: {0}")]
    Net(String),
    /// The server answered with an error.
    #[error("the server answered with status {0}")]
    Status(u16),
    /// The map's details make no sense.
    #[error("the map's details are wrong")]
    Details,
}

impl From<gloo_net::Error> for GroundError {
    fn from(e: gloo_net::Error) -> Self {
        Self::Net(e.to_string())
    }
}

#[derive(Deserialize)]
struct Versions {
    versions: Vec<String>,
}

#[derive(Deserialize)]
struct Details {
    size_m: f64,
    spacing_m: f64,
    levels: u8,
    parts: BTreeSet<String>,
    rev: String,
}

/// What a request brings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Heights,
    Shapes,
    /// The exact rocks.
    Rocks,
}

type Key = (Part, PieceId);
type Picture = Rc<Vec<u8>>;

/// What is loaded and on its way.
struct Pieces {
    wanted: Wanted<Key>,
    heights: BTreeMap<PieceId, PieceHeights>,
    shapes: BTreeMap<Key, Shapes>,
    /// Requests on their way.
    asked: BTreeMap<Key, AbortController>,
}

/// What the renderer was given last.
#[derive(Default)]
struct Shown {
    look: Option<Look>,
    plain: bool,
    pictures: BTreeMap<PieceId, (Look, Picture)>,
    ground: Vec<(PieceId, Look)>,
    /// The pieces of the last view whose ground was ready: they stay below the next ones.
    before: Vec<PieceId>,
    lines: Option<(u16, Vec<PieceId>)>,
    line_pieces: BTreeMap<(u16, PieceId), Contours>,
    shapes: Option<(Vec<PieceId>, Option<Vec<PieceId>>)>,
    places: Rc<[PlaceName]>,
}

/// What a view needs.
struct View {
    camera: Camera,
    screen: Screen,
    step_m: u16,
    /// In the level that fits the zoom.
    pieces: Vec<PieceId>,
    /// Level 0, when the exact rocks are shown.
    rocks: Option<Vec<PieceId>>,
}

/// A map on the server.
struct Map {
    /// Its path in the API.
    path: String,
    rev: String,
    grid: Grid,
    parts: BTreeSet<String>,
}

/// The map of a terrain, or that there is none.
pub struct Ground {
    map: Option<Map>,
    pieces: Rc<RefCell<Pieces>>,
    shown: RefCell<Shown>,
    view: RefCell<Option<View>>,
}

impl std::fmt::Debug for Ground {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let path = self.map.as_ref().map(|map| &map.path);
        f.debug_struct("Ground")
            .field("map", &path)
            .finish_non_exhaustive()
    }
}

impl Drop for Ground {
    fn drop(&mut self) {
        for request in self.pieces.borrow().asked.values() {
            request.abort();
        }
    }
}

impl Ground {
    /// Asks for the map of a terrain in the version a run was played on, or the newest.
    ///
    /// # Errors
    /// [`GroundError`]. That there is no map is no error: then a plain grid is shown.
    pub async fn open(
        terrain: &str,
        version: Option<&str>,
    ) -> Result<(Self, MapNote), GroundError> {
        let terrain = String::from(js_sys::encode_uri_component(terrain));
        let path = format!("/api/maps/{terrain}");
        let there = match checked(Request::get(&path).send().await?) {
            Ok(reply) => reply.json::<Versions>().await?.versions,
            Err(GroundError::Status(404)) => Vec::new(),
            Err(e) => return Err(e),
        };
        let (version, note) = choose(version, &there);
        let map = match version {
            None => None,
            Some(version) => {
                let path = format!("{path}/{version}");
                let details = checked(Request::get(&path).send().await?)?;
                let details: Details = details.json().await?;
                let grid = Grid::new(details.size_m, details.spacing_m, details.levels);
                Some(Map {
                    path,
                    rev: details.rev,
                    grid: grid.map_err(|_| GroundError::Details)?,
                    parts: details.parts,
                })
            }
        };
        let pieces = Pieces {
            wanted: Wanted::new(KEPT_BYTES),
            heights: BTreeMap::new(),
            shapes: BTreeMap::new(),
            asked: BTreeMap::new(),
        };
        let ground = Self {
            map,
            pieces: Rc::new(RefCell::new(pieces)),
            shown: RefCell::default(),
            view: RefCell::default(),
        };
        Ok((ground, note))
    }

    /// How a camera sees the whole map; none without a map.
    #[must_use]
    pub fn whole(&self) -> Option<Camera> {
        let grid = &self.map.as_ref()?.grid;
        let wide_m = grid.size_m();
        Some(Camera {
            middle: [wide_m / 2.0; 2],
            wide_m,
        })
    }

    /// How many pieces of the view are here and how many it needs, while some are loading.
    #[must_use]
    pub fn progress(&self) -> Option<(usize, usize)> {
        self.pieces.borrow().wanted.progress()
    }

    /// How many pieces of the view could not be loaded so far. They are asked for again.
    #[must_use]
    pub fn missing(&self) -> usize {
        self.pieces.borrow().wanted.missing()
    }

    /// To be called for every picture: asks for what the view needs, and shows what has come.
    /// `allowed` is false while something more important loads.
    pub fn frame(&self, render: &Render, look: Look, allowed: bool) {
        let mut shown = self.shown.borrow_mut();
        if shown.look.replace(look) != Some(look) {
            render.set_look(look);
        }
        let Some(map) = &self.map else {
            if !std::mem::replace(&mut shown.plain, true) {
                render.plain(true);
            }
            return;
        };
        let mut view = self.view.borrow_mut();
        let (camera, screen) = (render.camera(), render.screen());
        if screen.width < 1.0 || screen.height < 1.0 {
            return;
        }
        let now_ms = now_ms();
        if !matches!(&*view, Some(v) if v.camera == camera && v.screen == screen) {
            let new = map.view(camera, screen);
            let mut pieces = self.pieces.borrow_mut();
            pieces.wanted.view(now_ms, map.needs(&new));
            *view = Some(new);
        }
        let Some(view) = &*view else { return };

        let next = self.pieces.borrow_mut().wanted.next(now_ms, allowed);
        for key in next.stop {
            if let Some(request) = self.pieces.borrow_mut().asked.remove(&key) {
                request.abort();
            }
        }
        for key in next.ask {
            self.ask(map, key);
        }
        let mut pieces = self.pieces.borrow_mut();
        for (part, id) in pieces.wanted.dropped() {
            if part == Part::Heights {
                pieces.heights.remove(&id);
                shown.pictures.remove(&id);
            } else {
                pieces.shapes.remove(&(part, id));
            }
        }
        shown.ground(render, map, &pieces, view, look);
        shown.lines(render, map, &pieces, view);
        shown.shapes(render, &pieces, view);
    }

    /// The named places of the shown pieces, for [`Names::step`](crate::Names::step). The same `Rc`
    /// until they change.
    #[must_use]
    pub fn places(&self) -> Rc<[PlaceName]> {
        self.shown.borrow().places.clone()
    }

    fn ask(&self, map: &Map, key: Key) {
        // Without one the request just cannot be stopped.
        let stop = AbortController::new().ok();
        let signal = stop.as_ref().map(AbortController::signal);
        let pieces = self.pieces.clone();
        if let Some(stop) = stop {
            pieces.borrow_mut().asked.insert(key, stop);
        }
        let path = map.piece_path(key);
        spawn_local(async move {
            let request = Request::get(&path).abort_signal(signal.as_ref());
            let reply = async { Ok(checked(request.send().await?)?.binary().await?) };
            let reply: Result<Vec<u8>, GroundError> = reply.await;
            if signal.is_some_and(|signal| signal.aborted()) {
                return;
            }
            let mut pieces = pieces.borrow_mut();
            pieces.asked.remove(&key);
            pieces.take(key, reply.ok());
        });
    }
}

impl Pieces {
    fn take(&mut self, key: Key, reply: Option<Vec<u8>>) {
        let bytes = reply.and_then(|reply| match key.0 {
            Part::Heights => {
                let heights = PieceHeights::parse(&reply).ok()?;
                let bytes = heights.bytes() + PICTURE_BYTES;
                self.heights.insert(key.1, heights);
                Some(bytes)
            }
            Part::Shapes | Part::Rocks => {
                let shapes = Shapes::parse(&reply).ok()?;
                let bytes = shapes.bytes();
                self.shapes.insert(key, shapes);
                Some(bytes)
            }
        });
        match bytes {
            Some(bytes) => self.wanted.arrived(key, bytes),
            None => self.wanted.failed(now_ms(), key),
        }
    }

    /// Those of the pieces that are here, once no others come for the first time.
    fn ready(&self, part: Part, pieces: &[PieceId]) -> Option<Vec<PieceId>> {
        let ready = self.wanted.ready(pieces.iter().map(|id| (part, *id)))?;
        Some(ready.into_iter().map(|(_, id)| id).collect())
    }

    fn shapes(&self, part: Part, pieces: &[PieceId]) -> Vec<&Shapes> {
        let shapes = pieces.iter().map(|id| self.shapes.get(&(part, *id)));
        shapes.flatten().collect()
    }
}

impl Map {
    fn has(&self, part: &str) -> bool {
        self.parts.contains(part)
    }

    fn view(&self, camera: Camera, screen: Screen) -> View {
        let metres_per_pixel = camera.metres_per_pixel(screen);
        let exact = self.has("rocks") && exact_rocks(metres_per_pixel);
        View {
            camera,
            screen,
            step_m: contour_step(metres_per_pixel),
            pieces: self.grid.in_view(camera, screen),
            rocks: exact.then(|| self.grid.around(camera, screen, 0)),
        }
    }

    /// The coarsest ground first, then the pieces from the middle.
    fn needs(&self, view: &View) -> Vec<Key> {
        let heights = self.has("heights");
        let whole = self.grid.whole();
        let first = heights.then_some((Part::Heights, whole));
        let pieces = view.pieces.iter().flat_map(|id| {
            let ground = (heights && *id != whole).then_some((Part::Heights, *id));
            ground.into_iter().chain([(Part::Shapes, *id)])
        });
        let rocks = view.rocks.iter().flatten().map(|id| (Part::Rocks, *id));
        first.into_iter().chain(pieces).chain(rocks).collect()
    }

    fn piece_path(&self, (part, id): Key) -> String {
        let Self { path, rev, .. } = self;
        let PieceId { level, x, y } = id;
        match part {
            Part::Heights => format!("{path}/heights/{level}/{x}/{y}?rev={rev}"),
            Part::Shapes => format!("{path}/shapes/{level}/{x}/{y}?rev={rev}"),
            Part::Rocks => format!("{path}/rocks/{x}/{y}?rev={rev}"),
        }
    }
}

impl Shown {
    /// What is here of the ground: the coarsest piece, the last complete view, then this one.
    fn ground(&mut self, render: &Render, map: &Map, pieces: &Pieces, view: &View, look: Look) {
        let ready = pieces.ready(Part::Heights, &view.pieces);
        if let Some(ready) = ready.filter(|ready| *ready != self.before) {
            self.before = ready;
        }
        let mut ground: Vec<(PieceId, Look)> = Vec::new();
        let all = [map.grid.whole()].into_iter();
        for id in all.chain(self.before.iter().chain(&view.pieces).copied()) {
            if pieces.heights.contains_key(&id) && !ground.contains(&(id, look)) {
                ground.push((id, look));
            }
        }
        if ground == self.ground {
            return;
        }
        let mut given = Vec::new();
        for (id, look) in &ground {
            let Some(heights) = pieces.heights.get(id) else {
                continue;
            };
            let place = map.grid.place(*id);
            let new = || (*look, Rc::new(paint(heights, &place, *look)));
            let painted = self.pictures.entry(*id).or_insert_with(new);
            if painted.0 != *look {
                *painted = new();
            }
            given.push((*id, place, painted.1.clone()));
        }
        render.ground(&given);
        self.ground = ground;
    }

    /// Contour lines of a view that is ready; until then the old ones stay.
    fn lines(&mut self, render: &Render, map: &Map, pieces: &Pieces, view: &View) {
        let Some(ids) = pieces.ready(Part::Heights, &view.pieces) else {
            return;
        };
        let key = (view.step_m, ids);
        if self.lines.as_ref() == Some(&key) {
            return;
        }
        let mut all = Contours::default();
        for id in &key.1 {
            let Some(heights) = pieces.heights.get(id) else {
                continue;
            };
            let new = || contours(heights, &map.grid.place(*id), view.step_m);
            let one = self
                .line_pieces
                .entry((view.step_m, *id))
                .or_insert_with(new);
            all.thin.extend(&one.thin);
            all.strong.extend(&one.strong);
            all.coast.extend(&one.coast);
        }
        self.line_pieces
            .retain(|(step, id), _| *step == key.0 && key.1.contains(id));
        render.contours(&all);
        self.lines = Some(key);
    }

    /// Shapes of a view that is ready; until then the old ones stay. The large rocks are shown until
    /// all exact ones are here.
    fn shapes(&mut self, render: &Render, pieces: &Pieces, view: &View) {
        let Some(ids) = pieces.ready(Part::Shapes, &view.pieces) else {
            return;
        };
        let exact = view.rocks.as_ref();
        let exact = exact.and_then(|ids| {
            let ready = pieces.ready(Part::Rocks, ids)?;
            (ready.len() == ids.len()).then_some(ready)
        });
        let key = (ids, exact);
        if self.shapes.as_ref() != Some(&key) {
            let rocks = key.1.as_ref();
            let rocks = rocks.map(|ids| pieces.shapes(Part::Rocks, ids));
            let shapes = Shapes::join(pieces.shapes(Part::Shapes, &key.0), rocks);
            render.shapes(&shapes);
            let places: Vec<PlaceName> = shapes.all().iter().filter_map(PlaceName::of).collect();
            if places[..] != self.places[..] {
                self.places = places.into();
            }
            self.shapes = Some(key);
        }
    }
}

fn checked(reply: Response) -> Result<Response, GroundError> {
    if reply.ok() {
        Ok(reply)
    } else {
        Err(GroundError::Status(reply.status()))
    }
}
