//! The bridge to the drawing, the only code that knows its library. Layers, the map and a camera
//! go in; a moved camera and clicks come out. The other side is `js/src/render.js`.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use hotwash_plugin_api::{
    Area, AreaShape, Fill, Label, Layer, Line, MarkerColour, Point, Share, Side, State, Stroke,
    Symbol, SymbolBook, SymbolKind, ThingId, Tone,
};
use js_sys::{Array, Float32Array, Object, Reflect, Uint32Array, Uint8Array};
use wasm_bindgen::intern;
use wasm_bindgen::prelude::*;
use web_sys::HtmlElement;

use crate::view::CELLS;
use crate::{
    Camera, Contours, Going, Look, Picture, PieceId, PiecePlace, PlaceName, Screen, ShapeKind,
    Shapes, Spot,
};

#[wasm_bindgen(module = "/js/dist/render.js")]
extern "C" {
    type Drawing;

    #[wasm_bindgen(js_name = hasWebGl2)]
    fn has_webgl2() -> bool;

    #[wasm_bindgen(constructor)]
    fn new(
        parent: &HtmlElement,
        moved: &Closure<dyn FnMut(f64, f64, f64)>,
        clicked: &Closure<dyn FnMut(u32, u32)>,
        rested: &Closure<dyn FnMut(u32, u32, f64, f64)>,
        lost: &Closure<dyn FnMut()>,
    ) -> Drawing;

    /// East, north, metres across the shorter side, width and height in pixels.
    #[wasm_bindgen(method)]
    fn camera(this: &Drawing) -> Vec<f64>;
    #[wasm_bindgen(method, js_name = lookAt)]
    fn look_at(this: &Drawing, east: f64, north: f64, wide_m: f64);
    #[wasm_bindgen(method, js_name = setLook)]
    fn set_look(this: &Drawing, name: &str);
    #[wasm_bindgen(method)]
    fn piece(this: &Drawing, id: &str, pixels: &[u8], cells: u32, west: f64, south: f64, side: f64);
    #[wasm_bindgen(method)]
    fn ground(this: &Drawing, ids: Array);
    #[wasm_bindgen(method)]
    fn shapes(this: &Drawing, kinds: Object);
    #[wasm_bindgen(method)]
    fn contours(this: &Drawing, thin: Float32Array, strong: Float32Array, coast: Float32Array);
    #[wasm_bindgen(method)]
    fn plain(this: &Drawing, on: bool);
    #[wasm_bindgen(method, js_name = symbolBook)]
    fn symbol_book(this: &Drawing, own: Array);
    #[wasm_bindgen(method)]
    fn draw(this: &Drawing, layers: Array, picked: Uint32Array, places: Option<Object>);
    #[wasm_bindgen(method)]
    fn close(this: &Drawing);
}

/// The browser cannot draw the map: it has no WebGL2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the browser has no WebGL2")]
pub struct NoWebGl2;

/// What comes back from the map.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Event {
    /// The person moved or zoomed the map.
    Moved(Camera),
    /// The person clicked a thing, or none.
    Clicked(Option<ThingId>),
    /// The mouse came to rest on a thing, at this place in pixels from the left and top of the map, or
    /// none: it or the map moved on. Never for a finger.
    Rested(Option<(ThingId, [f64; 2])>),
    /// The browser took the drawing context away, or did not give one: nothing is drawn any more.
    Lost,
}

type Pixels = Rc<Vec<u8>>;

/// The drawn map in an element of the page. Dropping it takes the map away.
pub struct Render {
    drawing: Drawing,
    /// The pieces of ground the other side has.
    ground: RefCell<BTreeMap<PieceId, Pixels>>,
    /// What was drawn last.
    drawn: RefCell<Option<Picture>>,
    /// The layers of that picture as the other side has them, by plugin and layer.
    packed: RefCell<BTreeMap<String, Object>>,
    /// The plugins' own symbols.
    book: RefCell<SymbolBook>,
    _moved: Closure<dyn FnMut(f64, f64, f64)>,
    _clicked: Closure<dyn FnMut(u32, u32)>,
    _rested: Closure<dyn FnMut(u32, u32, f64, f64)>,
    _lost: Closure<dyn FnMut()>,
}

impl std::fmt::Debug for Render {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Render").finish_non_exhaustive()
    }
}

impl Drop for Render {
    fn drop(&mut self) {
        self.drawing.close();
    }
}

impl Render {
    /// Makes the map in `parent` and fills it. `on` is called for what happens there, never from
    /// within a call of this type.
    ///
    /// # Errors
    /// [`NoWebGl2`].
    pub fn new(parent: &HtmlElement, on: impl FnMut(Event) + 'static) -> Result<Self, NoWebGl2> {
        if !has_webgl2() {
            return Err(NoWebGl2);
        }
        let on: Rc<RefCell<dyn FnMut(Event)>> = Rc::new(RefCell::new(on));
        let tell = || {
            let on = on.clone();
            move |event| (on.borrow_mut())(event)
        };
        let (moved, clicked, rested, lost) = (tell(), tell(), tell(), tell());
        let moved = Closure::new(move |east, north, wide_m| {
            moved(Event::Moved(Camera {
                middle: [east, north],
                wide_m,
            }));
        });
        let clicked =
            Closure::new(move |kind, number| clicked(Event::Clicked(thing(kind, number))));
        let rested = Closure::new(move |kind, number, x, y| {
            rested(Event::Rested(
                thing(kind, number).map(|thing| (thing, [x, y])),
            ));
        });
        let lost = Closure::new(move || lost(Event::Lost));
        let drawing = Drawing::new(parent, &moved, &clicked, &rested, &lost);
        Ok(Self {
            drawing,
            ground: RefCell::default(),
            drawn: RefCell::default(),
            packed: RefCell::default(),
            book: RefCell::default(),
            _moved: moved,
            _clicked: clicked,
            _rested: rested,
            _lost: lost,
        })
    }

    /// Changes the colours of everything but the ground, which is painted for a look.
    pub fn set_look(&self, look: Look) {
        self.drawing.set_look(match look {
            Look::Dark => "dark",
            Look::Game => "game",
        });
    }

    /// Moves the map.
    pub fn look_at(&self, camera: Camera) {
        let [east, north] = camera.middle;
        self.drawing.look_at(east, north, camera.wide_m);
    }

    /// Where the map is now.
    #[must_use]
    pub fn camera(&self) -> Camera {
        camera(&self.drawing).0
    }

    /// The size of the map on the screen.
    #[must_use]
    pub fn screen(&self) -> Screen {
        camera(&self.drawing).1
    }

    /// Shows these pieces of ground and no others, the first at the bottom. The pictures are
    /// those of [`crate::paint`]; one that is there already is not handed over again.
    pub fn ground(&self, pieces: &[(PieceId, PiecePlace, Pixels)]) {
        let mut there = self.ground.borrow_mut();
        let name = |id: PieceId| format!("{}-{}-{}", id.level, id.x, id.y);
        for (id, place, picture) in pieces {
            if !there.get(id).is_some_and(|old| Rc::ptr_eq(old, picture)) {
                let (west, south) = (place.west, place.south);
                let side = place.side_m;
                self.drawing
                    .piece(&name(*id), picture, CELLS, west, south, side);
            }
        }
        *there = pieces.iter().map(|(id, _, p)| (*id, p.clone())).collect();
        let ids = pieces.iter().map(|(id, ..)| JsValue::from(name(*id)));
        self.drawing.ground(ids.collect());
    }

    /// Shows these shapes of the map and no others. The names of places come with a picture.
    pub fn shapes(&self, shapes: &Shapes) {
        let kinds = Object::new();
        for (kind, name) in [
            (ShapeKind::Forest, "forest"),
            (ShapeKind::Water, "water"),
            (ShapeKind::Road, "road"),
            (ShapeKind::Building, "building"),
            (ShapeKind::Wall, "wall"),
            (ShapeKind::Rock, "rock"),
        ] {
            let all = || shapes.all().iter().filter(|shape| shape.kind == kind);
            let points: Vec<f32> = all()
                .flat_map(|s| s.points.as_flattened())
                .copied()
                .collect();
            let of = Object::new();
            set(&of, "points", floats(&points));
            set(&of, "counts", numbers(all().map(|s| s.points.len())));
            set(
                &of,
                "widths",
                floats(&all().map(|s| s.width_m).collect::<Vec<_>>()),
            );
            let rings = |s: &crate::Shape| JsValue::from(Uint32Array::from(&s.rings[..]));
            set(&of, "rings", all().map(rings).collect::<Array>());
            set(&of, "classes", texts(all().map(|s| &*s.class)));
            set(&kinds, name, of);
        }
        self.drawing.shapes(kinds);
    }

    /// Shows these contour lines and no others.
    pub fn contours(&self, lines: &Contours) {
        self.drawing.contours(
            floats(&lines.thin),
            floats(&lines.strong),
            floats(&lines.coast),
        );
    }

    /// Shows a plain background with a grid of 1 km, for a terrain without a map.
    pub fn plain(&self, on: bool) {
        self.drawing.plain(on);
    }

    /// Takes the own symbols of the build's plugins, before the first picture that has one.
    pub fn set_symbols(&self, book: &SymbolBook) {
        let shape = |shape: &hotwash_plugin_api::SymbolShape| {
            let of = Object::new();
            set(&of, "turns", shape.turns);
            let strokes = shape.strokes.iter().map(|stroke| {
                let (points, closed) = match stroke {
                    Stroke::Closed(points) => (points, true),
                    Stroke::Open(points) => (points, false),
                };
                let of = Object::new();
                set(&of, "points", floats(points.as_flattened()));
                set(&of, "closed", closed);
                JsValue::from(of)
            });
            set(&of, "strokes", strokes.collect::<Array>());
            JsValue::from(of)
        };
        self.drawing
            .symbol_book(book.shapes().iter().map(shape).collect());
        *self.book.borrow_mut() = book.clone();
        *self.drawn.borrow_mut() = None;
    }

    /// Draws a picture. What is picked gets a ring. The same picture again costs nothing, so that
    /// a paused replay rests, and a layer that is as before is not made again.
    pub fn draw(&self, picture: Picture) {
        let mut drawn = self.drawn.borrow_mut();
        if drawn.as_ref() == Some(&picture) {
            return;
        }
        let book = self.book.borrow();
        let is_as_before = |plugin: &str, layer: &Layer| {
            let before = drawn.as_ref();
            before.is_some_and(|before| is_as_in(before, plugin, layer, &picture))
        };
        let spots = spots_by_layer(&picture);
        let old_spots = drawn.as_ref().map_or_default(spots_by_layer);
        let mut old = self.packed.borrow_mut();
        let mut packed = BTreeMap::new();
        let list = Array::new();
        for (plugin, layers) in picture.layers() {
            for layer in layers {
                let Some(id) = id(layer) else { continue };
                let id = format!("{plugin}.{id}");
                let of_layer = spots.get(&id).copied();
                let kept = old.remove(&id).filter(|_| {
                    is_as_before(plugin, layer) && old_spots.get(&id).copied() == of_layer
                });
                let of = kept.unwrap_or_else(|| {
                    let of = pack(layer, &picture, &book, of_layer.unwrap_or_default());
                    set(&of, "id", &*id);
                    of
                });
                set(&of, "opacity", picture.opacity(layer));
                list.push(&of);
                packed.insert(id, of);
            }
        }
        let was_going = drawn.as_ref().map_or(&[][..], Picture::going);
        for (at, going) in picture.going().iter().enumerate() {
            let id = format!("{}.{}-going-{at}", going.plugin, going.lines.id());
            let is_as_before = |was: &Going| was.lines == going.lines;
            let kept = old.remove(&id);
            let kept = kept.filter(|_| was_going.get(at).is_some_and(is_as_before));
            let of = kept.unwrap_or_else(|| {
                let of = pack(&Layer::Lines(going.lines.clone()), &picture, &book, &[]);
                set(&of, "id", &*id);
                of
            });
            set(&of, "opacity", going.strength);
            list.push(&of);
            packed.insert(id, of);
        }
        *old = packed;
        let marked = picture
            .picked()
            .iter()
            .map(|thing| thing_code(Some(*thing)));
        let marked: Vec<u32> = marked.flat_map(<[u32; 2]>::from).collect();
        let is_new = drawn.as_ref().map(Picture::places) != Some(picture.places());
        let places = is_new.then(|| place_names(picture.places()));
        let marked = Uint32Array::from(&marked[..]);
        self.drawing.draw(list, marked, places);
        *drawn = Some(picture);
    }
}

/// Whether a layer looks as it did in the picture before.
fn is_as_in(before: &Picture, plugin: &str, layer: &Layer, now: &Picture) -> bool {
    let mut of_plugin = before.layers().iter().filter(|(name, _)| *name == plugin);
    let is_same = of_plugin.any(|(_, all)| {
        let of_id = all.iter().find(|old| id(old) == id(layer));
        of_id == Some(layer)
    });
    // How a symbol looks also depends on what other plugins change about its thing.
    let is_same_thing = |thing: ThingId| {
        before.is_strong(thing) == now.is_strong(thing) && before.signs(thing) == now.signs(thing)
    };
    let symbols = match layer {
        Layer::Symbols(all) => all.entries(),
        _ => &[],
    };
    is_same && symbols.iter().filter_map(|s| s.thing).all(is_same_thing)
}

fn camera(drawing: &Drawing) -> (Camera, Screen) {
    let numbers = drawing.camera();
    let at = |i: usize| numbers.get(i).copied().unwrap_or(1.0);
    let camera = Camera {
        middle: [at(0), at(1)],
        wide_m: at(2),
    };
    let screen = Screen {
        width: at(3),
        height: at(4),
    };
    (camera, screen)
}

/// The names are the same few in every picture, so the browser keeps them.
fn set(object: &Object, key: &'static str, value: impl Into<JsValue>) {
    // Fails only for objects that are frozen, which these are not.
    let _ = Reflect::set(object, &intern(key).into(), &value.into());
}

fn floats(numbers: &[f32]) -> Float32Array {
    Float32Array::from(numbers)
}

fn numbers(all: impl Iterator<Item = usize>) -> Uint32Array {
    let all = all.map(|n| u32::try_from(n).unwrap_or(u32::MAX));
    Uint32Array::from(&all.collect::<Vec<_>>()[..])
}

fn texts<'a>(all: impl Iterator<Item = &'a str>) -> Array {
    all.map(JsValue::from_str).collect()
}

/// A thing as two numbers; kind 0 is none.
fn thing_code(thing: Option<ThingId>) -> (u32, u32) {
    match thing {
        Some(ThingId::Man(n)) => (1, n),
        Some(ThingId::Vehicle(n)) => (2, n),
        Some(ThingId::Group(n)) => (3, n),
        Some(ThingId::Cluster(n)) => (4, n),
        // None, and kinds that this crate does not know yet.
        _ => (0, 0),
    }
}

fn thing(kind: u32, number: u32) -> Option<ThingId> {
    match kind {
        1 => Some(ThingId::Man(number)),
        2 => Some(ThingId::Vehicle(number)),
        3 => Some(ThingId::Group(number)),
        4 => Some(ThingId::Cluster(number)),
        _ => None,
    }
}

/// The row of a tone in the table of `js/src/tones.js`; from 100 on the scale, 200 its end.
fn tone_code(tone: Tone) -> u8 {
    match tone {
        Tone::Side(Side::West) => 0,
        Tone::Side(Side::East) => 1,
        Tone::Side(Side::Independent) => 2,
        Tone::Side(Side::Civilian) => 3,
        Tone::Side(Side::Unknown) => 4,
        Tone::Plain => 5,
        Tone::Muted => 6,
        Tone::Good => 7,
        Tone::Warning => 8,
        Tone::Bad => 9,
        Tone::Shot => 10,
        Tone::Marker(colour) => match colour {
            MarkerColour::Black => 11,
            MarkerColour::Grey => 12,
            MarkerColour::Red => 13,
            MarkerColour::Brown => 14,
            MarkerColour::Orange => 15,
            MarkerColour::Yellow => 16,
            MarkerColour::Khaki => 17,
            MarkerColour::Green => 18,
            MarkerColour::Blue => 19,
            MarkerColour::Pink => 20,
            MarkerColour::White => 21,
        },
        Tone::Scale(share) => 100 + percent(share),
    }
}

fn percent(share: Share) -> u8 {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "from 0 to 100"
    )]
    let percent = (share.get() * 100.0).round() as u8;
    percent
}

/// The columns all kinds of entries have.
fn common<T>(
    of: &Object,
    entries: &[T],
    look: impl Fn(&T) -> (Tone, Share),
    thing: impl Fn(&T) -> Option<ThingId>,
) {
    let tones: Vec<u8> = entries.iter().map(|e| tone_code(look(e).0)).collect();
    let strengths: Vec<u8> = entries.iter().map(|e| percent(look(e).1)).collect();
    let things = entries
        .iter()
        .map(|e| <[u32; 2]>::from(thing_code(thing(e))));
    let things: Vec<[u32; 2]> = things.collect();
    set(of, "tones", Uint8Array::from(&tones[..]));
    set(of, "strengths", Uint8Array::from(&strengths[..]));
    set(of, "things", Uint32Array::from(things.as_flattened()));
}

fn places<'a>(all: impl Iterator<Item = &'a [f32; 3]>) -> Float32Array {
    floats(all.copied().collect::<Vec<_>>().as_flattened())
}

fn bytes<T>(entries: &[T], of: impl Fn(&T) -> u8) -> Uint8Array {
    Uint8Array::from(&entries.iter().map(of).collect::<Vec<_>>()[..])
}

/// The id of a layer of a kind that this crate knows.
fn id(layer: &Layer) -> Option<&'static str> {
    match layer {
        Layer::Symbols(layer) => Some(layer.id()),
        Layer::Lines(layer) => Some(layer.id()),
        Layer::Areas(layer) => Some(layer.id()),
        Layer::Points(layer) => Some(layer.id()),
        Layer::Labels(layer) => Some(layer.id()),
        _ => None,
    }
}

/// A layer as the other side takes it.
fn pack(layer: &Layer, picture: &Picture, book: &SymbolBook, spots: &[Option<Spot>]) -> Object {
    let of = Object::new();
    match layer {
        Layer::Symbols(layer) => symbols(&of, layer.entries(), picture, book),
        Layer::Lines(layer) => lines(&of, layer.entries()),
        Layer::Areas(layer) => areas(&of, layer.entries()),
        Layer::Points(layer) => points(&of, layer.entries()),
        Layer::Labels(layer) => labels(&of, layer.entries(), spots),
        // Has no id, so it does not come here.
        _ => {}
    }
    of
}

/// The number of a symbol in `js/src/symbols.js`: the built-in ones, the end of a line, and then
/// the plugins' own.
fn symbol_code(kind: SymbolKind, book: &SymbolBook) -> usize {
    match kind {
        SymbolKind::Dead => 1,
        SymbolKind::Vehicle => 2,
        SymbolKind::Group => 3,
        SymbolKind::Own(name) => book.index(name).map_or(0, |own| own + 5),
        // A man, and kinds that this crate does not know yet.
        _ => 0,
    }
}

fn symbols(of: &Object, all: &[Symbol], picture: &Picture, book: &SymbolBook) {
    set(of, "kind", "symbols");
    common(of, all, |s| (s.tone, s.strength), |s| s.thing);
    set(of, "places", places(all.iter().map(|s| &s.place)));
    set(
        of,
        "headings",
        floats(&all.iter().map(|s| s.heading).collect::<Vec<_>>()),
    );
    let kinds = all.iter().map(|s| symbol_code(s.kind, book));
    set(of, "symbols", numbers(kinds));
    let strong = |s: &Symbol| s.thing.is_some_and(|thing| picture.is_strong(thing));
    set(of, "strong", bytes(all, |s| u8::from(strong(s))));
    set(of, "marked", bytes(all, marked));
    set(of, "signs", signs(all, picture, book));
    let state = |s: &Symbol| match s.state {
        State::Other => 0,
        State::Unconscious => 1,
        State::Dead => 2,
    };
    set(of, "states", bytes(all, state));
}

/// The signs beside the symbols: whose each is, which symbol, its tone and its place in the row.
fn signs(all: &[Symbol], picture: &Picture, book: &SymbolBook) -> Object {
    let signs: Vec<(usize, usize, u8, usize)> = all
        .iter()
        .enumerate()
        .filter_map(|(at, symbol)| Some((at, picture.signs(symbol.thing?))))
        .flat_map(|(at, signs)| {
            let sign = signs.iter().enumerate();
            sign.map(move |(slot, (name, tone))| {
                let symbol = symbol_code(SymbolKind::Own(*name), book);
                (at, symbol, tone_code(*tone), slot)
            })
        })
        .collect();
    let of = Object::new();
    set(&of, "at", numbers(signs.iter().map(|s| s.0)));
    set(&of, "symbols", numbers(signs.iter().map(|s| s.1)));
    set(&of, "tones", bytes(&signs, |s| s.2));
    set(&of, "slots", numbers(signs.iter().map(|s| s.3)));
    of
}

fn lines(of: &Object, all: &[Line]) {
    set(of, "kind", "lines");
    common(of, all, |l| (l.tone, l.strength), |l| l.thing);
    set(of, "places", places(all.iter().flat_map(|l| &l.points)));
    set(of, "counts", numbers(all.iter().map(|l| l.points.len())));
    set(
        of,
        "widths",
        floats(&all.iter().map(|l| l.width_px).collect::<Vec<_>>()),
    );
    set(of, "dashed", bytes(all, |l| u8::from(l.dashed)));
    set(of, "arrows", bytes(all, |l| u8::from(l.arrow)));
}

/// Whether a symbol is marked for somebody it stands for: 1, or 2 for a man, whose ring is small.
fn marked(symbol: &Symbol) -> u8 {
    match symbol.kind {
        _ if !symbol.is_picked => 0,
        SymbolKind::Man => 2,
        _ => 1,
    }
}

fn areas(of: &Object, all: &[Area]) {
    set(of, "kind", "areas");
    common(of, all, |a| (a.tone, a.strength), |a| a.thing);
    let shape = |area: &Area| -> JsValue {
        let shape = Object::new();
        match &area.shape {
            AreaShape::Circle { middle, radius_m } => {
                set(&shape, "middle", floats(middle));
                set(&shape, "radius", *radius_m);
            }
            AreaShape::Rings(rings) => {
                let ring = |r: &Vec<[f32; 2]>| JsValue::from(floats(r.as_flattened()));
                set(&shape, "rings", rings.iter().map(ring).collect::<Array>());
            }
        }
        shape.into()
    };
    set(of, "shapes", all.iter().map(shape).collect::<Array>());
    set(of, "inside", bytes(all, |a| u8::from(a.fill != Fill::Edge)));
    set(of, "edge", bytes(all, |a| u8::from(a.fill != Fill::Inside)));
}

fn points(of: &Object, all: &[Point]) {
    set(of, "kind", "points");
    common(of, all, |p| (p.tone, p.strength), |p| p.thing);
    set(of, "places", places(all.iter().map(|p| &p.place)));
    set(
        of,
        "radii",
        floats(&all.iter().map(|p| p.radius_m).collect::<Vec<_>>()),
    );
}

/// Those that have a spot. Without any spots all are above their things.
fn labels(of: &Object, all: &[Label], spots: &[Option<Spot>]) {
    let spot = |at: usize| spots.get(at).copied().unwrap_or(Some(Spot::Above));
    let shown = all.iter().enumerate();
    let shown = shown.filter_map(|(at, label)| Some((label, spot(at)?)));
    let shown: Vec<(&Label, Spot)> = shown.collect();
    set(of, "kind", "labels");
    common(of, &shown, |(l, _)| (l.tone, l.strength), |_| None);
    set(of, "places", places(shown.iter().map(|(l, _)| &l.place)));
    set(of, "texts", texts(shown.iter().map(|(l, _)| &*l.text)));
    let offsets: Vec<[f32; 2]> = shown.iter().map(|(_, spot)| spot.offset()).collect();
    set(of, "offsets", floats(offsets.as_flattened()));
}

/// The spots of each layer of labels, by plugin and layer.
fn spots_by_layer(picture: &Picture) -> BTreeMap<String, &[Option<Spot>]> {
    let mut left = picture.spots();
    let mut by_layer = BTreeMap::new();
    for (plugin, layers) in picture.layers() {
        for layer in layers {
            let Layer::Labels(all) = layer else { continue };
            let (of_layer, others) = left.split_at(all.entries().len().min(left.len()));
            by_layer.insert(format!("{plugin}.{}", all.id()), of_layer);
            left = others;
        }
    }
    by_layer
}

fn place_names(all: &[PlaceName]) -> Object {
    let of = Object::new();
    let points: Vec<f32> = all.iter().flat_map(PlaceName::place).collect();
    set(&of, "points", floats(&points));
    set(&of, "names", texts(all.iter().map(PlaceName::name)));
    let sizes: Vec<f32> = all.iter().map(PlaceName::size_px).collect();
    set(&of, "sizes", floats(&sizes));
    of
}
