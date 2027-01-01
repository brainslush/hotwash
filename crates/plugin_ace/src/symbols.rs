//! The symbols the plugin brings along.

use hotwash_plugin_api::{Stroke, SymbolName, SymbolShape};

pub(crate) const UNCONSCIOUS: SymbolName = SymbolName::new("ace.unconscious");
pub(crate) const BLEEDING: SymbolName = SymbolName::new("ace.bleeding");
pub(crate) const ARREST: SymbolName = SymbolName::new("ace.arrest");

/// All of them.
pub(crate) const ALL: &[SymbolShape] = &[LYING, DROP, HEART];

/// A man who lies on his back: head and body.
const LYING: SymbolShape = SymbolShape {
    name: UNCONSCIOUS,
    turns: false,
    strokes: &[
        Stroke::Closed(&[
            [-0.95, 0.0],
            [-0.85, 0.25],
            [-0.6, 0.35],
            [-0.35, 0.25],
            [-0.25, 0.0],
            [-0.35, -0.25],
            [-0.6, -0.35],
            [-0.85, -0.25],
        ]),
        Stroke::Closed(&[[-0.1, 0.4], [0.95, 0.2], [0.95, -0.2], [-0.1, -0.4]]),
    ],
};

/// A drop of blood.
const DROP: SymbolShape = SymbolShape {
    name: BLEEDING,
    turns: false,
    strokes: &[Stroke::Closed(&[
        [0.0, 1.0],
        [0.4, 0.2],
        [0.6, -0.3],
        [0.4, -0.8],
        [0.0, -1.0],
        [-0.4, -0.8],
        [-0.6, -0.3],
        [-0.4, 0.2],
    ])],
};

/// A heart.
const HEART: SymbolShape = SymbolShape {
    name: ARREST,
    turns: false,
    strokes: &[Stroke::Closed(&[
        [0.0, -0.95],
        [-0.9, 0.05],
        [-0.95, 0.5],
        [-0.65, 0.85],
        [-0.25, 0.8],
        [0.0, 0.45],
        [0.25, 0.8],
        [0.65, 0.85],
        [0.95, 0.5],
        [0.9, 0.05],
    ])],
};
