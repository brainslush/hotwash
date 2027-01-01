//! Which names are on the map, and on which side of their things: none covers another.

use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use hotwash_plugin_api::{Label, SymbolKind, ThingId};

use crate::{Picture, Shape, ShapeKind};

/// A letter's width as a share of its size, in the font of the map.
const LETTER: f32 = 0.6;
/// From here on letters are twice as wide.
const WIDE_LETTERS: char = '\u{1100}';
/// A line's height as a share of its size, with some space around.
const LINE: f32 = 1.25;
const LABEL_PX: f32 = 12.0;
/// From a thing to the middle of a name above or below it.
const UP_PX: f32 = 18.0;
/// From a thing to the nearest letter of a name beside it.
const ASIDE_PX: f32 = 14.0;
/// How far a symbol reaches from its place.
const SYMBOL_PX: f32 = 9.0;
/// A name that was hidden comes back when it has this much space on each side: else it would come
/// and go while men move.
const SPARE_PX: f32 = 4.0;

/// Where a label stands beside its thing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Spot {
    /// Above it.
    #[default]
    Above,
    /// Below it.
    Below,
    /// Beginning to the right of it.
    Right,
    /// Ending to the left of it.
    Left,
}

/// The name of a place on the map.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaceName {
    name: Arc<str>,
    place: [f32; 2],
    size_px: f32,
    /// The lower, the sooner it gets room.
    rank: u8,
    /// It is shown while a pixel is fewer metres than this.
    below: f32,
}

impl PlaceName {
    /// None for a shape that is no place or has no name.
    #[must_use]
    pub fn of(shape: &Shape) -> Option<Self> {
        if shape.kind != ShapeKind::Place || shape.name.trim().is_empty() {
            return None;
        }
        let (rank, size_px, below) = match &*shape.class {
            "NameCityCapital" => (0, 17.0, f32::INFINITY),
            "NameCity" => (1, 16.0, f32::INFINITY),
            "NameVillage" => (2, 14.0, 20.0),
            "NameMarine" => (3, 12.0, 10.0),
            _ => (4, 12.0, 5.0),
        };
        Some(Self {
            name: shape.name.as_str().into(),
            place: *shape.points.first()?,
            size_px,
            rank,
            below,
        })
    }

    /// The name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// East and north in metres: the middle of the name.
    #[must_use]
    pub fn place(&self) -> [f32; 2] {
        self.place
    }

    /// How large its letters are.
    #[must_use]
    pub fn size_px(&self) -> f32 {
        self.size_px
    }
}

impl Spot {
    const ALL: [Self; 4] = [Self::Above, Self::Below, Self::Right, Self::Left];

    /// From the thing to the name, in pixels to the right and down: to its middle for one above or
    /// below, else to its nearest letter.
    pub(crate) fn offset(self) -> [f32; 2] {
        match self {
            Self::Above => [0.0, -UP_PX],
            Self::Below => [0.0, UP_PX],
            Self::Right => [ASIDE_PX, 0.0],
            Self::Left => [-ASIDE_PX, 0.0],
        }
    }
}

/// How a name was in the picture before.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Was {
    New,
    Hidden,
    At(Spot),
}

impl Was {
    fn spare(self) -> f32 {
        if self == Self::Hidden {
            SPARE_PX
        } else {
            0.0
        }
    }
}

/// The width and height of a text, in pixels.
#[expect(clippy::cast_precision_loss, reason = "a few lines")]
fn size(text: &str, size_px: f32) -> [f32; 2] {
    let wide = |line: &str| -> f32 {
        let letters = line.chars();
        let letters = letters.map(|c| {
            if c < WIDE_LETTERS {
                LETTER
            } else {
                2.0 * LETTER
            }
        });
        letters.sum()
    };
    let widest = text.split('\n').map(wide).fold(0.0, f32::max);
    let lines = text.split('\n').count() as f32;
    [widest * size_px, lines * LINE * size_px]
}

/// What a name covers, in pixels of the whole map: moving the map changes nothing.
#[derive(Debug, Clone, Copy)]
struct Room {
    from: [f64; 2],
    to: [f64; 2],
}

impl Room {
    fn around(middle: [f64; 2], size: [f32; 2]) -> Self {
        let half = size.map(|px| f64::from(px) / 2.0);
        Self {
            from: [middle[0] - half[0], middle[1] - half[1]],
            to: [middle[0] + half[0], middle[1] + half[1]],
        }
    }

    fn with_spare(self, px: f32) -> Self {
        let px = f64::from(px);
        Self {
            from: self.from.map(|v| v - px),
            to: self.to.map(|v| v + px),
        }
    }

    fn overlaps(&self, other: &Self) -> bool {
        (0..2).all(|axis| self.from[axis] < other.to[axis] && other.from[axis] < self.to[axis])
    }

    fn is_free_of(&self, taken: &[Self]) -> bool {
        !taken.iter().any(|other| self.overlaps(other))
    }
}

/// By what a name is known again in the next picture. A text goes by its hash: this is worked out for
/// every name of every picture, and two with the same hash only share the spot they had.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Key {
    Thing(ThingId, &'static str, &'static str),
    Text(u64, &'static str, &'static str),
    Place(u64, [u32; 2]),
}

fn hash(text: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

/// Tells names apart that are known by the same: the first, the second and so on.
#[derive(Default)]
struct Numbers(BTreeMap<Key, usize>);

impl Numbers {
    fn of(&mut self, key: Key) -> (Key, usize) {
        let next = self.0.entry(key).or_default();
        *next += 1;
        (key, *next)
    }
}

/// How much a thing on the map matters.
#[derive(Debug, Clone, Copy)]
struct Weight<'a> {
    is_picked: bool,
    is_marker: bool,
    men: &'a [u32],
}

/// The lower, the sooner a label gets room: first by what it belongs to, then by the most men.
fn rank(weight: Option<Weight<'_>>) -> (u8, usize) {
    match weight {
        Some(of) if of.is_picked => (0, usize::MAX - of.men.len()),
        Some(of) if of.is_marker => (1, usize::MAX - of.men.len()),
        Some(_) => (2, 0),
        None => (3, 0),
    }
}

/// Finds room for the names of each picture, and remembers where they were in the one before.
#[derive(Debug, Default)]
pub struct Names {
    /// None for one that was hidden.
    before: BTreeMap<(Key, usize), Option<Spot>>,
    /// The same for the men of the markers: a marker goes by its first man, who may leave it.
    men: BTreeMap<(u32, &'static str, &'static str), Option<Spot>>,
}

impl Names {
    fn was(&self, key: &(Key, usize)) -> Was {
        self.before.get(key).copied().map_or(Was::New, Was::from)
    }

    /// How the name of a marker was: as that of the marker most of its men come from.
    fn was_of_men(&self, of: &Key, men: &[u32]) -> Was {
        let Key::Thing(_, plugin, layer) = *of else {
            return Was::New;
        };
        let mut count = BTreeMap::<Option<Spot>, usize>::new();
        for man in men {
            if let Some(spot) = self.men.get(&(*man, plugin, layer)) {
                *count.entry(*spot).or_default() += 1;
            }
        }
        let most = count.into_iter().max_by_key(|(_, men)| *men);
        most.map_or(Was::New, |(spot, _)| Was::from(spot))
    }
}

impl From<Option<Spot>> for Was {
    fn from(spot: Option<Spot>) -> Self {
        spot.map_or(Self::Hidden, Self::At)
    }
}

impl Names {
    /// Gives each label of the picture a spot or none, and takes those of the places that have room.
    pub fn step(&mut self, metres_per_pixel: f32, places: &[PlaceName], picture: &mut Picture) {
        let on_map = |east: f32, north: f32| {
            [east, -north].map(|metres| f64::from(metres) / f64::from(metres_per_pixel))
        };
        let mut weights = BTreeMap::<ThingId, Weight>::new();
        let mut symbols = Vec::new();
        for symbol in picture.symbols() {
            let middle = on_map(symbol.place[0], symbol.place[1]);
            symbols.push((symbol.thing, Room::around(middle, [2.0 * SYMBOL_PX; 2])));
            if let Some(thing) = symbol.thing {
                let weight = Weight {
                    is_picked: symbol.is_picked || picture.picked().contains(&thing),
                    is_marker: symbol.kind == SymbolKind::Group,
                    men: &symbol.men,
                };
                weights.insert(thing, weight);
            }
        }
        let mut now = BTreeMap::new();
        let mut now_men = BTreeMap::new();
        let mut numbers = Numbers::default();
        let mut taken = Vec::new();

        let labels = picture.labels().map(|of| {
            let (key, label) = known_by(of);
            let weight = label.thing.and_then(|thing| weights.get(&thing).copied());
            let men = weight.map_or(&[][..], |of| of.men);
            let key = numbers.of(key);
            let was = if men.is_empty() {
                self.was(&key)
            } else {
                self.was_of_men(&key.0, men)
            };
            (key, label, weight, was)
        });
        let labels: Vec<_> = labels.collect();
        let mut order: Vec<usize> = (0..labels.len()).collect();
        order.sort_by_cached_key(|at| {
            let (_, _, weight, was) = &labels[*at];
            (rank(*weight), !matches!(was, Was::At(_)))
        });
        let mut spots = vec![None; labels.len()];
        for at in order {
            let (key, label, weight, was) = &labels[at];
            if label.text.trim().is_empty() {
                continue;
            }
            let size = size(&label.text, LABEL_PX);
            let [x, y] = on_map(label.place[0], label.place[1]);
            let room = |spot: Spot| {
                let [right, down] = spot.offset();
                let half = match spot {
                    Spot::Above | Spot::Below => 0.0,
                    Spot::Right => size[0] / 2.0,
                    Spot::Left => -size[0] / 2.0,
                };
                let (right, down) = (f64::from(right + half), f64::from(down));
                Room::around([x + right, y + down], size)
            };
            let spot = find(*was, &taken, room, |room| {
                let others = symbols
                    .iter()
                    .filter(|(thing, _)| thing.is_none() || *thing != label.thing);
                !others.into_iter().any(|(_, symbol)| room.overlaps(symbol))
            });
            taken.extend(spot.map(room));
            spots[at] = spot;
            if let Key::Thing(_, plugin, layer) = key.0 {
                let men = weight.iter().flat_map(|of| of.men);
                now_men.extend(men.map(|man| ((*man, plugin, layer), spot)));
            }
            now.insert(*key, spot);
        }

        let mut shown: Vec<((Key, usize), &PlaceName)> = places
            .iter()
            .filter(|place| metres_per_pixel < place.below)
            .map(|place| {
                let key = Key::Place(hash(&place.name), place.place.map(f32::to_bits));
                (numbers.of(key), place)
            })
            .collect();
        shown.sort_by_cached_key(|(key, place)| (place.rank, !matches!(self.was(key), Was::At(_))));
        shown.retain(|(key, place)| {
            let [east, north] = place.place;
            let room = Room::around(on_map(east, north), size(&place.name, place.size_px));
            let is_shown = room.with_spare(self.was(key).spare()).is_free_of(&taken);
            taken.extend(is_shown.then_some(room));
            now.insert(*key, is_shown.then_some(Spot::Above));
            is_shown
        });
        let shown = shown.into_iter().map(|(_, place)| place.clone()).collect();
        self.before = now;
        self.men = now_men;
        picture.set_names(spots, shown);
    }
}

fn known_by<'a>(
    (plugin, layer, label): (&'static str, &'static str, &'a Label),
) -> (Key, &'a Label) {
    let key = match label.thing {
        Some(thing) => Key::Thing(thing, plugin, layer),
        None => Key::Text(hash(&label.text), plugin, layer),
    };
    (key, label)
}

/// The spot it had, else the first that covers neither names nor symbols, else no names.
fn find(
    was: Was,
    taken: &[Room],
    room: impl Fn(Spot) -> Room,
    is_off_symbols: impl Fn(&Room) -> bool,
) -> Option<Spot> {
    let is_free = |spot: &Spot| room(*spot).with_spare(was.spare()).is_free_of(taken);
    if let Was::At(spot) = was {
        if is_free(&spot) {
            return Some(spot);
        }
    }
    let free: Vec<Spot> = Spot::ALL.into_iter().filter(is_free).collect();
    let best = free.iter().find(|spot| is_off_symbols(&room(**spot)));
    best.or(free.first()).copied()
}
