//! One picture of all plugins: their layers, with what they change about each other's things.

use std::collections::{BTreeMap, BTreeSet};
#[cfg(target_arch = "wasm32")]
use std::sync::Arc;

use hotwash_plugin_api::{
    Change, Entries, Entry, Label, Layer, LayerError, Share, State, Stress, Symbol, SymbolBook,
    SymbolKind, SymbolName, ThingId, Tone,
};

use crate::{Camera, Going, PlaceName, Screen, Spot};

/// The most signs beside a thing.
const SIGNS: usize = 3;
/// What a faint thing keeps of its strength.
const DIM: f32 = 0.35;
/// How much more than the place of all men the first view shows.
const AROUND: f64 = 1.2;
/// The first view shows at least this many metres.
const CLOSEST_M: f64 = 300.0;

/// What one plugin has to say for a picture.
#[derive(Debug, Clone)]
pub struct Part {
    /// The plugin.
    pub plugin: &'static str,
    /// Its layers, or why there are none.
    pub layers: Result<Vec<Layer>, LayerError>,
    /// Its changes.
    pub changes: Vec<Change>,
}

/// Something that is missing in a picture, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// The plugin it is missing from.
    pub plugin: &'static str,
    /// Why.
    pub why: String,
}

/// A picture, ready to draw.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Picture {
    layers: Vec<(&'static str, Vec<Layer>)>,
    changed: BTreeMap<ThingId, Changed>,
    picked: Vec<ThingId>,
    problems: Vec<Problem>,
    /// Lines from before that go, and how far the new ones have come in their place.
    pub(crate) going: Option<(f32, Vec<Going>)>,
    spots: Vec<Option<Spot>>,
    places: Vec<PlaceName>,
}

/// All changes of one thing together.
#[derive(Debug, Clone, Default, PartialEq)]
struct Changed {
    symbol: Option<(State, SymbolName)>,
    signs: Vec<(SymbolName, Tone)>,
    stress: Stress,
}

impl Changed {
    fn add(&mut self, change: &Change, known: impl Fn(SymbolName) -> bool) {
        if let Some((state, name)) = change.symbol.filter(|(_, name)| known(*name)) {
            if self.symbol.is_none_or(|(highest, _)| state > highest) {
                self.symbol = Some((state, name));
            }
        }
        let signs = change.signs.iter().filter(|(name, _)| known(*name));
        self.signs.extend(signs);
        self.signs.truncate(SIGNS);
        self.stress = match (self.stress, change.stress) {
            (Stress::Dim, _) | (_, Stress::Dim) => Stress::Dim,
            (Stress::Strong, _) | (_, Stress::Strong) => Stress::Strong,
            _ => Stress::Normal,
        };
    }
}

impl Picture {
    /// Joins what the plugins say, which come in the order of the build (`docs/plugins.md`,
    /// Changing another plugin's thing).
    #[must_use]
    pub fn join(parts: Vec<Part>, book: &SymbolBook, picked: &[ThingId]) -> Self {
        let mut picture = Self {
            picked: picked.to_vec(),
            ..Self::default()
        };
        let mut changed: BTreeMap<ThingId, Changed> = BTreeMap::new();
        for part in parts {
            let layers = match part.layers {
                Ok(layers) => layers,
                Err(why) => {
                    picture.problem(part.plugin, why.to_string());
                    continue;
                }
            };
            for name in used(&layers, &part.changes) {
                if book.index(name).is_none() {
                    picture.problem(part.plugin, format!("this build has no symbol {name}"));
                }
            }
            for change in &part.changes {
                let all = changed.entry(change.thing).or_default();
                all.add(change, |name| book.index(name).is_some());
            }
            picture.layers.push((part.plugin, layers));
        }
        let mut there = BTreeSet::new();
        for (_, layers) in &mut picture.layers {
            for layer in layers {
                things(layer, &mut there);
                apply(layer, &changed, book);
            }
        }
        changed.retain(|thing, _| there.contains(thing));
        picture.changed = changed;
        picture
    }

    fn problem(&mut self, plugin: &'static str, why: String) {
        self.problems.push(Problem { plugin, why });
    }

    /// The layers of each plugin in the order of the build, with the changes in them.
    #[must_use]
    pub fn layers(&self) -> &[(&'static str, Vec<Layer>)] {
        &self.layers
    }

    pub(crate) fn layers_mut(&mut self) -> impl Iterator<Item = &mut Layer> {
        self.layers.iter_mut().flat_map(|(_, layers)| layers)
    }

    /// The labels of all layers, each with its plugin and the id of its layer.
    pub(crate) fn labels(&self) -> impl Iterator<Item = (&'static str, &'static str, &Label)> {
        self.layers.iter().flat_map(|(plugin, layers)| {
            let labels = layers.iter().filter_map(|layer| match layer {
                Layer::Labels(all) => Some((all.id(), all.entries())),
                _ => None,
            });
            labels.flat_map(move |(id, all)| all.iter().map(move |label| (*plugin, id, label)))
        })
    }

    /// What a thing of an earlier picture is in this one, if it is still there. A marker goes by its first
    /// man, who may leave it: of one that had these men it is the one with more than half of them.
    #[must_use]
    pub fn follow(&self, thing: ThingId, men: &[u32]) -> Option<ThingId> {
        if !matches!(thing, ThingId::Cluster(_)) || men.is_empty() {
            return self.has(thing).then_some(thing);
        }
        let had = |symbol: &&Symbol| {
            let stayed = symbol.men.iter().filter(|man| men.contains(man));
            2 * stayed.count() > men.len()
        };
        let mut markers = self.symbols().filter(|s| s.kind == SymbolKind::Group);
        markers.find(had)?.thing
    }

    /// The markers and their men.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn markers(&self) -> impl Iterator<Item = (ThingId, Arc<[u32]>)> + '_ {
        let markers = self.symbols().filter(|s| s.kind == SymbolKind::Group);
        markers.filter_map(|marker| Some((marker.thing?, marker.men.clone())))
    }

    /// Whether a thing is on the map.
    fn has(&self, thing: ThingId) -> bool {
        let mut there = BTreeSet::new();
        let layers = self.layers.iter().flat_map(|(_, layers)| layers);
        layers.for_each(|layer| things(layer, &mut there));
        there.contains(&thing)
    }

    pub(crate) fn symbols(&self) -> impl Iterator<Item = &Symbol> {
        let layers = self.layers.iter().flat_map(|(_, layers)| layers);
        let symbols = layers.filter_map(|layer| match layer {
            Layer::Symbols(all) => Some(all.entries()),
            _ => None,
        });
        symbols.flatten()
    }

    pub(crate) fn set_names(&mut self, spots: Vec<Option<Spot>>, places: Vec<PlaceName>) {
        self.spots = spots;
        self.places = places;
    }

    /// Where each label stands, layer by layer; none for one without room. Empty before
    /// [`Names::step`](crate::Names::step): then all are above their things.
    #[must_use]
    pub fn spots(&self) -> &[Option<Spot>] {
        &self.spots
    }

    /// The names of places that have room.
    #[must_use]
    pub fn places(&self) -> &[PlaceName] {
        &self.places
    }

    /// The lines from before that fade away, the older ones first.
    #[must_use]
    pub fn going(&self) -> &[Going] {
        self.going.as_ref().map_or(&[], |(_, going)| going)
    }

    /// How strong a layer is while others go in its place.
    #[must_use]
    pub fn opacity(&self, layer: &Layer) -> f32 {
        match (&self.going, layer) {
            (Some((share, _)), Layer::Lines(lines)) if lines.is_fading() => *share,
            _ => 1.0,
        }
    }

    /// The small symbols beside a thing.
    #[must_use]
    pub fn signs(&self, thing: ThingId) -> &[(SymbolName, Tone)] {
        self.changed.get(&thing).map_or(&[], |all| &all.signs)
    }

    /// Whether a plugin wants the thing to stand out.
    #[must_use]
    pub fn is_strong(&self, thing: ThingId) -> bool {
        let all = self.changed.get(&thing);
        all.is_some_and(|all| all.stress == Stress::Strong)
    }

    /// A view of everyone alive, with some space around; of the dead if nobody is; none if there
    /// is no one.
    #[must_use]
    pub fn around_men(&self, on: Screen) -> Option<Camera> {
        let (dead, alive): (Vec<&Symbol>, Vec<&Symbol>) = self
            .symbols()
            .partition(|symbol| symbol.state == State::Dead);
        let all = if alive.is_empty() { dead } else { alive };
        let along = |axis: usize| {
            let places = all.iter().map(|symbol| f64::from(symbol.place[axis]));
            let ends = places.map(|m| (m, m));
            let (from, to) = ends.reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))?;
            Some((f64::midpoint(from, to), (to - from) * AROUND))
        };
        let ((east, across), (north, up)) = (along(0)?, along(1)?);
        let metres_per_pixel = (across / on.width.max(1.0)).max(up / on.height.max(1.0));
        let wide_m = metres_per_pixel * on.width.min(on.height).max(1.0);
        Some(Camera {
            middle: [east, north],
            wide_m: wide_m.max(CLOSEST_M),
        })
    }

    /// What the person picked.
    #[must_use]
    pub fn picked(&self) -> &[ThingId] {
        &self.picked
    }

    /// What is missing.
    #[must_use]
    pub fn problems(&self) -> &[Problem] {
        &self.problems
    }
}

/// The own symbols a plugin asks for, each once.
fn used(layers: &[Layer], changes: &[Change]) -> BTreeSet<SymbolName> {
    let in_layers = layers.iter().flat_map(|layer| match layer {
        Layer::Symbols(all) => all.entries(),
        _ => &[],
    });
    let in_layers = in_layers.filter_map(|symbol| match symbol.kind {
        SymbolKind::Own(name) => Some(name),
        _ => None,
    });
    let in_changes = changes.iter().flat_map(|change| {
        let symbol = change.symbol.iter().map(|(_, name)| *name);
        symbol.chain(change.signs.iter().map(|(name, _)| *name))
    });
    in_layers.chain(in_changes).collect()
}

/// Adds the things of a layer.
fn things(layer: &Layer, to: &mut BTreeSet<ThingId>) {
    match layer {
        Layer::Symbols(all) => to.extend(all.entries().iter().filter_map(|e| e.thing)),
        Layer::Lines(all) => to.extend(all.entries().iter().filter_map(|e| e.thing)),
        Layer::Areas(all) => to.extend(all.entries().iter().filter_map(|e| e.thing)),
        Layer::Points(all) => to.extend(all.entries().iter().filter_map(|e| e.thing)),
        // Labels stand for nothing, and kinds this crate does not know yet are not drawn.
        _ => {}
    }
}

/// Puts the changes into a layer.
fn apply(layer: &mut Layer, changed: &BTreeMap<ThingId, Changed>, book: &SymbolBook) {
    // Signs are drawn beside a thing and are no change of its entry.
    let is_dim = |thing: Option<ThingId>| {
        let all = thing.and_then(|thing| changed.get(&thing));
        all.is_some_and(|all| all.stress == Stress::Dim)
    };
    let dim = |strength: &mut Share, thing: Option<ThingId>| {
        if is_dim(thing) {
            *strength = Share::new(strength.get() * DIM);
        }
    };
    let has_symbol = |thing: Option<ThingId>| {
        let all = thing.and_then(|thing| changed.get(&thing));
        all.is_some_and(|all| all.symbol.is_some())
    };
    let is_unknown = |kind| matches!(kind, SymbolKind::Own(name) if book.index(name).is_none());
    let symbols = |symbol: &Symbol| {
        is_dim(symbol.thing) || has_symbol(symbol.thing) || is_unknown(symbol.kind)
    };
    match layer {
        Layer::Symbols(all) => touch(all, symbols, |symbol| {
            dim(&mut symbol.strength, symbol.thing);
            let change = symbol.thing.and_then(|thing| changed.get(&thing)?.symbol);
            match (change, symbol.kind) {
                (Some((state, name)), _) if state >= symbol.state => {
                    symbol.state = state;
                    symbol.kind = SymbolKind::Own(name);
                }
                (_, SymbolKind::Own(name)) if book.index(name).is_none() => {
                    symbol.kind = SymbolKind::Man;
                }
                _ => {}
            }
        }),
        Layer::Lines(all) => touch(all, |e| is_dim(e.thing), |e| dim(&mut e.strength, e.thing)),
        Layer::Areas(all) => touch(all, |e| is_dim(e.thing), |e| dim(&mut e.strength, e.thing)),
        Layer::Points(all) => touch(all, |e| is_dim(e.thing), |e| dim(&mut e.strength, e.thing)),
        _ => {}
    }
}

/// Changes the entries of a layer, if there is one to change: a layer that stays the same is shared,
/// not copied. No change here makes an entry that is refused.
fn touch<T: Entry + Clone>(
    layer: &mut Entries<T>,
    is_touched: impl Fn(&T) -> bool,
    change: impl Fn(&mut T),
) {
    if !layer.entries().iter().any(is_touched) {
        return;
    }
    let mut all = layer.entries().to_vec();
    all.iter_mut().for_each(change);
    if let Ok(new) = Entries::new(layer.id(), all) {
        *layer = new;
    }
}
