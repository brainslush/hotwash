//! A plugin's own symbols: which are taken and which are not.
#![cfg(not(target_arch = "wasm32"))]

use hotwash_plugin_api::view_core::SampleGap;
use hotwash_plugin_api::{
    Plugin, Read, Scene, Stroke, SymbolBook, SymbolError, SymbolName, SymbolShape, TableError,
    Tables,
};

struct Demo(&'static [SymbolShape]);

impl Plugin for Demo {
    fn name(&self) -> &'static str {
        "demo"
    }

    fn reads(&self) -> &'static [Read] {
        &[]
    }

    fn symbols(&self) -> &'static [SymbolShape] {
        self.0
    }

    fn scene(&self, _: &Tables, _: SampleGap) -> Result<Box<dyn Scene>, TableError> {
        unimplemented!("only its symbols are looked at")
    }
}

const GOOD: SymbolShape = shape("demo.good", &[Stroke::Open(&[[-1.0, 0.0], [1.0, 0.0]])]);

const fn shape(name: &'static str, strokes: &'static [Stroke]) -> SymbolShape {
    SymbolShape {
        name: SymbolName::new(name),
        turns: false,
        strokes,
    }
}

#[test]
fn a_wrong_shape_is_left_out_and_named() {
    const LINE: &[Stroke] = &[Stroke::Open(&[[0.0, 0.0], [0.5, 0.5]])];
    const BAD: SymbolName = SymbolName::new("demo.bad");
    const CASES: [(&[SymbolShape], SymbolError); 6] = [
        (
            &[shape("ace.x", LINE), GOOD],
            SymbolError::ForeignName {
                name: SymbolName::new("ace.x"),
            },
        ),
        (&[GOOD, GOOD], SymbolError::Twice { name: GOOD.name }),
        (
            &[shape("demo.bad", &[]), GOOD],
            SymbolError::NoPoints { name: BAD },
        ),
        (
            &[
                shape("demo.bad", &[Stroke::Closed(&[[0.0, 0.0], [1.0, 0.0]])]),
                GOOD,
            ],
            SymbolError::NoPoints { name: BAD },
        ),
        (
            &[
                shape("demo.bad", &[Stroke::Open(&[[0.0, 0.0], [1.1, 0.0]])]),
                GOOD,
            ],
            SymbolError::Outside { name: BAD },
        ),
        (
            &[
                shape("demo.bad", &[Stroke::Open(&[[0.0, 0.0], [f32::NAN, 0.0]])]),
                GOOD,
            ],
            SymbolError::Outside { name: BAD },
        ),
    ];
    for (shapes, why) in CASES {
        let (book, wrong) = SymbolBook::new(&[&Demo(shapes)]);
        assert_eq!(wrong, [("demo", why)]);
        assert_eq!(book.shapes(), [GOOD]);
        assert_eq!(book.index(GOOD.name), Some(0));
    }
}
