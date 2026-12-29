//! The symbols a plugin brings along.

use std::fmt;

use crate::Plugin;

/// The name of a plugin's own symbol, `<plugin>.<name>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SymbolName(&'static str);

impl SymbolName {
    /// The name. [`SymbolBook`] looks whether it is one the plugin may give.
    #[must_use]
    pub const fn new(name: &'static str) -> Self {
        Self(name)
    }

    /// The name as text.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

impl fmt::Display for SymbolName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

/// A symbol a plugin draws itself. It has no colour: it gets that of the thing it stands for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SymbolShape {
    /// Its name.
    pub name: SymbolName,
    /// Whether it turns with the heading or always stands upright.
    pub turns: bool,
    /// What it is made of.
    pub strokes: &'static [Stroke],
}

/// A part of a symbol. Its points are to the right and to the front, from -1 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Stroke {
    /// A filled outline of three points or more.
    Closed(&'static [[f32; 2]]),
    /// A line of two points or more.
    Open(&'static [[f32; 2]]),
}

/// Why a symbol is not taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SymbolError {
    /// Its name does not begin with the plugin's.
    #[error("symbol {name} needs a name in the plugin's namespace")]
    ForeignName {
        /// The symbol.
        name: SymbolName,
    },
    /// The plugin has two of this name.
    #[error("symbol {name} is there twice")]
    Twice {
        /// The symbol.
        name: SymbolName,
    },
    /// It or one of its strokes has too few points to draw.
    #[error("symbol {name} has too few points")]
    NoPoints {
        /// The symbol.
        name: SymbolName,
    },
    /// A point is not within -1 to 1.
    #[error("symbol {name} has a point outside of -1 to 1")]
    Outside {
        /// The symbol.
        name: SymbolName,
    },
}

/// The own symbols of all plugins of a build, checked.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SymbolBook(Vec<SymbolShape>);

impl SymbolBook {
    /// The symbols in the order of the build, and those left out with their plugin and why.
    #[must_use]
    pub fn new(plugins: &[&dyn Plugin]) -> (Self, Vec<(&'static str, SymbolError)>) {
        let mut book = Self::default();
        let mut wrong = Vec::new();
        for plugin in plugins {
            for shape in plugin.symbols() {
                match book.check(plugin.name(), shape) {
                    Ok(()) => book.0.push(*shape),
                    Err(why) => wrong.push((plugin.name(), why)),
                }
            }
        }
        (book, wrong)
    }

    fn check(&self, plugin: &str, shape: &SymbolShape) -> Result<(), SymbolError> {
        let name = shape.name;
        let namespace = name.0.split_once('.').map(|(namespace, _)| namespace);
        if namespace != Some(plugin) {
            return Err(SymbolError::ForeignName { name });
        }
        if self.index(name).is_some() {
            return Err(SymbolError::Twice { name });
        }
        let enough = |stroke: &Stroke| match stroke {
            Stroke::Closed(points) => points.len() >= 3,
            Stroke::Open(points) => points.len() >= 2,
        };
        if shape.strokes.is_empty() || !shape.strokes.iter().all(enough) {
            return Err(SymbolError::NoPoints { name });
        }
        let inside = |stroke: &Stroke| {
            let (Stroke::Closed(points) | Stroke::Open(points)) = stroke;
            points
                .as_flattened()
                .iter()
                .all(|n| (-1.0..=1.0).contains(n))
        };
        if !shape.strokes.iter().all(inside) {
            return Err(SymbolError::Outside { name });
        }
        Ok(())
    }

    /// The symbols.
    #[must_use]
    pub fn shapes(&self) -> &[SymbolShape] {
        &self.0
    }

    /// The place of a symbol in [`SymbolBook::shapes`]; none for one that is not in the build.
    #[must_use]
    pub fn index(&self, name: SymbolName) -> Option<usize> {
        self.0.iter().position(|shape| shape.name == name)
    }
}
