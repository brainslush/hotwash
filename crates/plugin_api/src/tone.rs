//! What a thing means, from which the page picks its colour.

/// A side of the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    /// BLUFOR.
    West,
    /// OPFOR.
    East,
    /// Independent.
    Independent,
    /// Civilian.
    Civilian,
    /// Any other, and none.
    Unknown,
}

impl Side {
    /// The side for the recorder's word (`core.unit.side` and others).
    #[must_use]
    pub fn of(word: &str) -> Self {
        match word {
            "west" => Self::West,
            "east" => Self::East,
            "guer" => Self::Independent,
            "civ" => Self::Civilian,
            _ => Self::Unknown,
        }
    }
}

/// A colour a map marker can have in the game. The sides' marker colours are [`Tone::Side`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[expect(missing_docs, reason = "the colours name themselves")]
pub enum MarkerColour {
    Black,
    Grey,
    Red,
    Brown,
    Orange,
    Yellow,
    Khaki,
    Green,
    Blue,
    Pink,
    White,
}

/// A number from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Share(f32);

impl Share {
    /// All of it: 1.
    pub const FULL: Self = Self(1.0);

    /// Takes a number; below 0 and no number become 0, above 1 becomes 1.
    #[must_use]
    pub fn new(value: f32) -> Self {
        Self(if value.is_nan() {
            0.0
        } else {
            value.clamp(0.0, 1.0)
        })
    }

    /// The number.
    #[must_use]
    pub fn get(self) -> f32 {
        self.0
    }
}

/// What a thing means. A plugin never gives a colour: the page picks one for each look of the map.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tone {
    /// It belongs to a side.
    Side(Side),
    /// Nothing special.
    Plain,
    /// Less important than the rest.
    Muted,
    /// Good news.
    Good,
    /// Needs a look.
    Warning,
    /// Bad news.
    Bad,
    /// A shot.
    Shot,
    /// On a scale from 0, bad, to 1, good.
    Scale(Share),
    /// A map marker's own colour.
    Marker(MarkerColour),
}
