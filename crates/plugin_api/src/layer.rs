//! What a scene draws: what things are and where, in world metres, no type of the renderer.

use std::sync::Arc;

use crate::{Share, SymbolName, ThingId, Tone};

/// An entry that cannot be drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum LayerError {
    /// A place, heading, radius or width that is not a finite number.
    #[error("layer {id:?}: an entry has a value that is not a number")]
    NotANumber {
        /// The layer's id.
        id: &'static str,
    },
    /// A radius or width not over 0, a line under 2 points, a ring under 3 or an area without one.
    #[error("layer {id:?}: an entry has no extent")]
    TooSmall {
        /// The layer's id.
        id: &'static str,
    },
}

/// One kind of things to draw. Later layers come in later on top, as far as the kinds allow
/// (`docs/plugins.md`, "Layers").
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Layer {
    /// Symbols of men, vehicles and groups.
    Symbols(Symbols),
    /// Lines.
    Lines(Lines),
    /// Areas.
    Areas(Areas),
    /// Round points.
    Points(Points),
    /// Texts.
    Labels(Labels),
}

/// Symbols of one size on the screen.
pub type Symbols = Entries<Symbol>;
/// Lines.
pub type Lines = Entries<Line>;
/// Areas.
pub type Areas = Entries<Area>;
/// Points.
pub type Points = Entries<Point>;
/// Texts.
pub type Labels = Entries<Label>;

/// Entries of one kind that can all be drawn. A clone shares them, so a plugin can keep a layer
/// that stays the same for some pictures.
#[derive(Debug, Clone)]
pub struct Entries<T> {
    id: &'static str,
    all: Arc<Vec<T>>,
    is_fading: bool,
}

impl<T: PartialEq> PartialEq for Entries<T> {
    fn eq(&self, other: &Self) -> bool {
        let is_shared = Arc::ptr_eq(&self.all, &other.all);
        self.id == other.id && (is_shared || self.all == other.all)
    }
}

impl<T: Entry> Entries<T> {
    /// Takes the entries. The id is the plugin's own and stays the same from picture to picture.
    ///
    /// # Errors
    /// [`LayerError`] for the first entry that cannot be drawn.
    pub fn new(id: &'static str, entries: Vec<T>) -> Result<Self, LayerError> {
        for entry in &entries {
            if !entry.is_finite() {
                return Err(LayerError::NotANumber { id });
            }
            if !entry.has_extent() {
                return Err(LayerError::TooSmall { id });
            }
        }
        Ok(Self {
            id,
            all: Arc::new(entries),
            is_fading: false,
        })
    }
}

impl<T> Entries<T> {
    /// The layer's id.
    #[must_use]
    pub fn id(&self) -> &'static str {
        self.id
    }

    /// The entries.
    #[must_use]
    pub fn entries(&self) -> &[T] {
        &self.all
    }
}

impl Lines {
    /// Lines that belong to the markers of picked men: when these go apart or together, the page
    /// fades the lines from before over to the new ones.
    #[must_use]
    pub fn fading(self) -> Self {
        Self {
            is_fading: true,
            ..self
        }
    }

    /// Whether they fade over.
    #[must_use]
    pub fn is_fading(&self) -> bool {
        self.is_fading
    }
}

/// What a layer can hold; only the kinds here.
pub trait Entry: sealed::Checked {}

mod sealed {
    pub trait Checked {
        fn is_finite(&self) -> bool;
        fn has_extent(&self) -> bool;
    }
}

/// Which symbol.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SymbolKind {
    /// A man on foot.
    Man,
    /// A dead man.
    Dead,
    /// A vehicle.
    Vehicle,
    /// A group seen from far.
    Group,
    /// One of a plugin of the build ([`crate::SymbolBook`]).
    Own(SymbolName),
}

/// How a man or vehicle is. The later one counts for more.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum State {
    /// Alive and well, or nothing known.
    Other,
    /// Unconscious.
    Unconscious,
    /// Dead or destroyed.
    Dead,
}

/// A symbol on the map, of the same size at every zoom.
#[derive(Debug, Clone, PartialEq)]
pub struct Symbol {
    /// East, north and height in metres.
    pub place: [f32; 3],
    /// Degrees clockwise from north.
    pub heading: f32,
    /// What it means.
    pub tone: Tone,
    /// Which symbol.
    pub kind: SymbolKind,
    /// How it is.
    pub state: State,
    /// How strongly it shows.
    pub strength: Share,
    /// What it stands for; then it can be clicked.
    pub thing: Option<ThingId>,
    /// The men it stands for if they are several. When they are shown in other symbols than before,
    /// the page lets these slide apart or together.
    pub men: Arc<[u32]>,
    /// It stands for something picked without being that itself: then it is marked too.
    pub is_picked: bool,
}

/// A line through two points or more.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// East, north and height in metres.
    pub points: Vec<[f32; 3]>,
    /// What it means.
    pub tone: Tone,
    /// Dashed instead of solid.
    pub dashed: bool,
    /// With an arrow at its end.
    pub arrow: bool,
    /// Its width in pixels.
    pub width_px: f32,
    /// How strongly it shows.
    pub strength: Share,
    /// What it stands for; then it can be clicked.
    pub thing: Option<ThingId>,
}

/// An area on the ground.
#[derive(Debug, Clone, PartialEq)]
pub struct Area {
    /// Its outline.
    pub shape: AreaShape,
    /// What it means.
    pub tone: Tone,
    /// What of it is drawn.
    pub fill: Fill,
    /// How strongly it shows.
    pub strength: Share,
    /// What it stands for; then it can be clicked.
    pub thing: Option<ThingId>,
}

/// The outline of an area.
#[derive(Debug, Clone, PartialEq)]
pub enum AreaShape {
    /// A circle.
    Circle {
        /// East, north and height in metres.
        middle: [f32; 3],
        /// Its radius in metres.
        radius_m: f32,
    },
    /// The outer ring, then its holes, each point east and north in metres. The first point is not
    /// repeated at the end.
    Rings(Vec<Vec<[f32; 2]>>),
}

/// What of an area is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Fill {
    /// The inside, see-through.
    Inside,
    /// The edge.
    Edge,
    /// Both.
    Both,
}

/// A round point with a size on the ground, at least 2 pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct Point {
    /// East, north and height in metres.
    pub place: [f32; 3],
    /// What it means.
    pub tone: Tone,
    /// Its radius in metres.
    pub radius_m: f32,
    /// How strongly it shows.
    pub strength: Share,
    /// What it stands for; then it can be clicked.
    pub thing: Option<ThingId>,
}

/// A text beside a place, shown where there is room for it.
#[derive(Debug, Clone, PartialEq)]
pub struct Label {
    /// East, north and height in metres.
    pub place: [f32; 3],
    /// The text, shown as it is.
    pub text: String,
    /// What it means.
    pub tone: Tone,
    /// How strongly it shows.
    pub strength: Share,
    /// Whose name it is: the more that thing matters, the sooner the label gets a place. It is not
    /// clicked by that.
    pub thing: Option<ThingId>,
}

fn finite<const N: usize>(place: &[f32; N]) -> bool {
    place.iter().all(|v| v.is_finite())
}

impl Entry for Symbol {}
impl sealed::Checked for Symbol {
    fn is_finite(&self) -> bool {
        finite(&self.place) && self.heading.is_finite()
    }
    fn has_extent(&self) -> bool {
        true
    }
}

impl Entry for Line {}
impl sealed::Checked for Line {
    fn is_finite(&self) -> bool {
        self.points.iter().all(finite) && self.width_px.is_finite()
    }
    fn has_extent(&self) -> bool {
        self.points.len() >= 2 && self.width_px > 0.0
    }
}

impl Entry for Area {}
impl sealed::Checked for Area {
    fn is_finite(&self) -> bool {
        match &self.shape {
            AreaShape::Circle { middle, radius_m } => finite(middle) && radius_m.is_finite(),
            AreaShape::Rings(rings) => rings.iter().flatten().all(finite),
        }
    }
    fn has_extent(&self) -> bool {
        match &self.shape {
            AreaShape::Circle { radius_m, .. } => *radius_m > 0.0,
            AreaShape::Rings(rings) => !rings.is_empty() && rings.iter().all(|r| r.len() >= 3),
        }
    }
}

impl Entry for Point {}
impl sealed::Checked for Point {
    fn is_finite(&self) -> bool {
        finite(&self.place) && self.radius_m.is_finite()
    }
    fn has_extent(&self) -> bool {
        self.radius_m > 0.0
    }
}

impl Entry for Label {}
impl sealed::Checked for Label {
    fn is_finite(&self) -> bool {
        finite(&self.place)
    }
    fn has_extent(&self) -> bool {
        true
    }
}
