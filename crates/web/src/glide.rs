//! Markers that slide apart and together when their men are shown in other markers than before.

use std::collections::{BTreeMap, BTreeSet};

use hotwash_plugin_api::{Entries, Entry, Layer, Lines, State, Symbol, ThingId};

use crate::Picture;

/// How long a slide takes, in ms.
const SLIDE_MS: f64 = 500.0;
/// Who is further away than this from where he was shown, in pixels, does not slide.
const FARTHEST_PX: f32 = 200.0;
/// So many layers of lines go at once at most, however fast somebody zooms to and fro.
const MOST_GOING: usize = 6;

/// What was drawn last, and the slides that run.
#[derive(Debug, Default)]
pub struct Glide {
    /// The markers as the plugin gave them.
    given: Vec<Vec<u32>>,
    /// Those that were drawn, which are parts of them during a slide.
    drawn: Vec<Symbol>,
    /// The men of the markers of picked men, and the lines that belong to them.
    picked: Vec<Vec<u32>>,
    lines: Vec<(&'static str, Lines)>,
    slides: Vec<Slide>,
    fade: Option<Fade>,
}

/// Lines from before that go.
#[derive(Debug)]
struct Fade {
    began_ms: f64,
    /// Each with its strength at the beginning.
    from: Vec<Going>,
}

/// Lines of a plugin that go, and how strong they still are.
#[derive(Debug, Clone, PartialEq)]
pub struct Going {
    /// The plugin.
    pub plugin: &'static str,
    /// Its lines.
    pub lines: Lines,
    /// From 0 to 1.
    pub strength: f32,
}

/// Men who slide together from where they were drawn into the marker they are in now.
#[derive(Debug)]
struct Slide {
    began_ms: f64,
    men: Vec<u32>,
    from: Symbol,
}

impl Glide {
    /// Whether the next picture is another one although nothing else changes.
    #[must_use]
    pub fn is_running(&self) -> bool {
        !self.slides.is_empty() || self.fade.is_some()
    }

    /// Puts the markers of a picture where they are on their way. While they slide, it shows the
    /// parts that a marker from before and one of now have in common: each goes from the one to the
    /// other. After a jump in time nothing slides.
    pub fn step(
        &mut self,
        now_ms: f64,
        is_jump: bool,
        metres_per_pixel: f32,
        picture: &mut Picture,
    ) {
        let markers: Vec<Symbol> = markers(picture).cloned().collect();
        self.fade(now_ms, is_jump, &markers, picture);
        let given: Vec<Vec<u32>> = markers.iter().map(men).collect();
        self.slides
            .retain(|s| !is_jump && now_ms - s.began_ms < SLIDE_MS);
        if !is_jump {
            self.begin(now_ms, &given);
        }
        self.given = given;
        if self.slides.is_empty() {
            self.drawn = markers;
            return;
        }
        let way = Way {
            now_ms,
            farthest_m: FARTHEST_PX * metres_per_pixel,
            slides: &self.slides,
            of: whose(self.slides.iter().map(|slide| &slide.men[..])),
        };
        let mut moved = Vec::new();
        self.drawn.clear();
        for layer in picture.layers_mut() {
            replace(layer, |symbol: &Symbol| {
                let parts = way.parts(symbol);
                if let [one] = &parts[..] {
                    moved.push((symbol.place, one.place));
                }
                self.drawn
                    .extend(parts.iter().filter(|part| is_marker(part)).cloned());
                parts
            });
        }
        for layer in picture.layers_mut() {
            if let Layer::Labels(labels) = layer {
                let mut all = labels.entries().to_vec();
                for label in &mut all {
                    let to = moved.iter().find(|(from, _)| is_same(*from, label.place));
                    label.place = to.map_or(label.place, |(_, to)| *to);
                }
                put(labels, all);
            }
        }
    }
}

impl Fade {
    /// The lines that go, as strong as they are now.
    fn going(&self, now_ms: f64) -> Vec<Going> {
        let left = 1.0 - share(now_ms - self.began_ms);
        let weaker = |going: &Going| Going {
            strength: going.strength * left,
            ..going.clone()
        };
        self.from.iter().map(weaker).collect()
    }
}

impl Glide {
    /// Lets the men of each marker that goes apart or together slide from where they are drawn.
    /// All others go on as they are.
    fn begin(&mut self, now_ms: f64, given: &[Vec<u32>]) {
        let drawn: Vec<Vec<u32>> = self.drawn.iter().map(men).collect();
        let of = whose(drawn.iter().map(Vec::as_slice));
        for others in changed(&self.given, given) {
            self.slides
                .iter_mut()
                .for_each(|slide| slide.men.retain(|man| !others.contains(man)));
            let mut parts = BTreeMap::<usize, Vec<u32>>::new();
            for man in others {
                if let Some(from) = of.get(man) {
                    parts.entry(*from).or_default().push(*man);
                }
            }
            self.slides
                .extend(parts.into_iter().map(|(from, men)| Slide {
                    began_ms: now_ms,
                    men,
                    from: self.drawn[from].clone(),
                }));
        }
        self.slides.retain(|slide| !slide.men.is_empty());
    }

    /// Lets the lines of before go when the markers they belong to are others. Another marker far
    /// away does not make them flicker.
    fn fade(&mut self, now_ms: f64, is_jump: bool, markers: &[Symbol], picture: &mut Picture) {
        let picked = markers.iter().filter(|marker| marker.is_picked);
        let picked: Vec<Vec<u32>> = picked.map(men).collect();
        let lines = fading(picture);
        if is_jump {
            self.fade = None;
        } else if is_other(&self.picked, &picked) {
            // What is shown at this moment goes from there, the new lines come from nothing.
            let (mut from, come) = self.fade.take().map_or((Vec::new(), 1.0), |fade| {
                (fade.going(now_ms), share(now_ms - fade.began_ms))
            });
            let lines = std::mem::take(&mut self.lines).into_iter();
            from.extend(lines.map(|(plugin, lines)| Going {
                plugin,
                lines,
                strength: come,
            }));
            from.retain(|going| going.strength > 0.0);
            from.drain(..from.len().saturating_sub(MOST_GOING));
            let began_ms = now_ms;
            self.fade = Some(Fade { began_ms, from });
        }
        self.picked = picked;
        self.lines = lines;
        self.fade = self.fade.take().filter(|f| now_ms - f.began_ms < SLIDE_MS);
        let going = |fade: &Fade| (share(now_ms - fade.began_ms), fade.going(now_ms));
        picture.going = self.fade.as_ref().map(going);
    }
}

/// The lines of a picture that fade over.
fn fading(picture: &Picture) -> Vec<(&'static str, Lines)> {
    let layers = picture.layers().iter();
    let layers = layers.flat_map(|(plugin, all)| all.iter().map(move |layer| (*plugin, layer)));
    let lines = layers.filter_map(|(plugin, layer)| match layer {
        Layer::Lines(lines) if lines.is_fading() => Some((plugin, lines.clone())),
        _ => None,
    });
    lines.collect()
}

/// How far the parts are on their way.
struct Way<'a> {
    now_ms: f64,
    farthest_m: f32,
    slides: &'a [Slide],
    /// In which of these each man is.
    of: BTreeMap<u32, usize>,
}

impl Way<'_> {
    /// A marker in the parts it is made of, each where it is now.
    fn parts(&self, marker: &Symbol) -> Vec<Symbol> {
        if !is_marker(marker) {
            return vec![marker.clone()];
        }
        let (mut parts, mut new) = (BTreeMap::<usize, Vec<u32>>::new(), Vec::new());
        for man in men(marker) {
            match self.of.get(&man) {
                Some(slide) => parts.entry(*slide).or_default().push(man),
                None => new.push(man),
            }
        }
        let is_one = parts.len() == 1;
        let Some(mut first) = parts.first_entry() else {
            return vec![marker.clone()];
        };
        // Who was nowhere before goes with the first part.
        first.get_mut().extend(new);
        let part = |(slide, men): (usize, Vec<u32>)| {
            let slide = &self.slides[slide];
            let look = if is_one { marker } else { &slide.from };
            let share = share(self.now_ms - slide.began_ms);
            Symbol {
                place: self.between(slide.from.place, marker.place, share),
                thing: marker.thing,
                men: men.into(),
                ..look.clone()
            }
        };
        parts.into_iter().map(part).collect()
    }

    fn between(&self, from: [f32; 3], to: [f32; 3], share: f32) -> [f32; 3] {
        if (from[0] - to[0]).hypot(from[1] - to[1]) > self.farthest_m {
            return to;
        }
        std::array::from_fn(|i| from[i] + (to[i] - from[i]) * share)
    }
}

/// Slow at both ends.
fn share(since_ms: f64) -> f32 {
    #[expect(clippy::cast_possible_truncation, reason = "from 0 to 1")]
    let share = (since_ms / SLIDE_MS).clamp(0.0, 1.0) as f32;
    share * share * (3.0 - 2.0 * share)
}

/// Whether a symbol stands for living men.
fn is_marker(symbol: &Symbol) -> bool {
    let is_man = matches!(symbol.thing, Some(ThingId::Man(_)));
    symbol.state != State::Dead && (is_man || !symbol.men.is_empty())
}

fn men(symbol: &Symbol) -> Vec<u32> {
    match symbol.thing {
        Some(ThingId::Man(man)) if symbol.men.is_empty() => vec![man],
        _ => symbol.men.to_vec(),
    }
}

fn markers(picture: &Picture) -> impl Iterator<Item = &Symbol> {
    let layers = picture.layers().iter().flat_map(|(_, layers)| layers);
    let symbols = layers.flat_map(|layer| match layer {
        Layer::Symbols(all) => all.entries(),
        _ => &[],
    });
    symbols.filter(|symbol| is_marker(symbol))
}

fn whose<'a>(all: impl Iterator<Item = &'a [u32]>) -> BTreeMap<u32, usize> {
    let all = all.enumerate();
    all.flat_map(|(at, men)| men.iter().map(move |man| (*man, at)))
        .collect()
}

/// The markers of now in which men who were there before are together with others than then.
fn changed<'a>(before: &[Vec<u32>], now: &'a [Vec<u32>]) -> Vec<&'a [u32]> {
    if before == now {
        return Vec::new();
    }
    let of = whose(before.iter().map(Vec::as_slice));
    let from = |men: &[u32]| men.iter().filter_map(|man| of.get(man)).copied().collect();
    let from: Vec<BTreeSet<usize>> = now.iter().map(|men| from(men)).collect();
    let mut into = vec![0_usize; before.len()];
    from.iter().flatten().for_each(|marker| into[*marker] += 1);
    let is_other = |from: &BTreeSet<usize>| from.len() > 1 || from.iter().any(|m| into[*m] > 1);
    let others = now.iter().zip(&from).filter(|(_, from)| is_other(from));
    others.map(|(men, _)| &men[..]).collect()
}

/// Whether some men are together with others than before.
fn is_other(before: &[Vec<u32>], now: &[Vec<u32>]) -> bool {
    !changed(before, now).is_empty()
}

fn is_same(a: [f32; 3], b: [f32; 3]) -> bool {
    a.map(f32::to_bits) == b.map(f32::to_bits)
}

fn replace(layer: &mut Layer, mut with: impl FnMut(&Symbol) -> Vec<Symbol>) {
    if let Layer::Symbols(symbols) = layer {
        let all = symbols.entries().iter().flat_map(&mut with).collect();
        put(symbols, all);
    }
}

/// A place between two others is one, so no entry is refused.
fn put<T: Entry>(layer: &mut Entries<T>, all: Vec<T>) {
    if let Ok(new) = Entries::new(layer.id(), all) {
        *layer = new;
    }
}
