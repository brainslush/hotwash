//! How the changes of all plugins and the things on the map become one picture.
#![expect(clippy::unwrap_used, reason = "tests: a panic is the failure")]

use hotwash_plugin_api::view_core::SampleGap;
use hotwash_plugin_api::{
    Change, Layer, LayerError, Plugin, Read, Scene, Share, Side, State, Stress, Stroke, Symbol,
    SymbolBook, SymbolKind, SymbolName, SymbolShape, Symbols, TableError, Tables, ThingId, Tone,
};
use hotwash_web::{Part, Picture};

const MEDIC: SymbolName = SymbolName::new("a.medic");
const OUT: SymbolName = SymbolName::new("a.out");
const RADIO: SymbolName = SymbolName::new("a.radio");
const MAN: ThingId = ThingId::Man(1);
const DEAD: ThingId = ThingId::Man(2);

struct A;

impl Plugin for A {
    fn name(&self) -> &'static str {
        "a"
    }

    fn reads(&self) -> &'static [Read] {
        &[]
    }

    fn symbols(&self) -> &'static [SymbolShape] {
        const fn shape(name: SymbolName) -> SymbolShape {
            SymbolShape {
                name,
                turns: false,
                strokes: &[Stroke::Open(&[[0.0, 0.0], [1.0, 0.0]])],
            }
        }
        const ALL: &[SymbolShape] = &[shape(MEDIC), shape(OUT), shape(RADIO)];
        ALL
    }

    fn scene(&self, _: &Tables, _: SampleGap) -> Result<Box<dyn Scene>, TableError> {
        unimplemented!("only its symbols are looked at")
    }
}

/// Man 1 alive and man 2 dead.
fn men() -> Layer {
    let man = |thing, kind, state| Symbol {
        place: [10.0, 20.0, 0.0],
        heading: 90.0,
        tone: Tone::Side(Side::West),
        kind,
        state,
        strength: Share::FULL,
        thing: Some(thing),
    };
    let all = vec![
        man(MAN, SymbolKind::Man, State::Other),
        man(DEAD, SymbolKind::Dead, State::Dead),
    ];
    Layer::Symbols(Symbols::new("men", all).unwrap())
}

fn change(thing: ThingId) -> Change {
    Change {
        thing,
        symbol: None,
        signs: Vec::new(),
        stress: Stress::Normal,
    }
}

/// The picture of the men with the changes of two more plugins, the first in the build first.
fn joined(first: Vec<Change>, second: Vec<Change>) -> Picture {
    let part = |plugin, layers, changes| Part {
        plugin,
        layers: Ok(layers),
        changes,
    };
    let parts = vec![
        part("core", vec![men()], Vec::new()),
        part("a", Vec::new(), first),
        part("b", Vec::new(), second),
    ];
    Picture::join(parts, &SymbolBook::new(&[&A]).0, None)
}

fn symbols(picture: &Picture) -> &[Symbol] {
    let [Layer::Symbols(men)] = &picture.layers()[0].1[..] else {
        panic!("want the men, got {picture:?}");
    };
    men.entries()
}

#[test]
fn which_change_wins() {
    let to = |thing, state, name| Change {
        symbol: Some((state, name)),
        ..change(thing)
    };
    let own = SymbolKind::Own;
    let cases = [
        (
            vec![to(MAN, State::Other, MEDIC)],
            vec![],
            [own(MEDIC), SymbolKind::Dead],
        ),
        (
            vec![to(MAN, State::Other, MEDIC)],
            vec![to(MAN, State::Unconscious, OUT)],
            [own(OUT), SymbolKind::Dead],
        ),
        (
            vec![to(MAN, State::Other, MEDIC)],
            vec![to(MAN, State::Other, OUT)],
            [own(MEDIC), SymbolKind::Dead],
        ),
        (
            vec![to(DEAD, State::Unconscious, OUT)],
            vec![],
            [SymbolKind::Man, SymbolKind::Dead],
        ),
        (
            vec![to(DEAD, State::Dead, OUT)],
            vec![],
            [SymbolKind::Man, own(OUT)],
        ),
    ];
    let before = joined(vec![], vec![]);
    for (first, second, want) in cases {
        let picture = joined(first.clone(), second);
        let kinds: Vec<SymbolKind> = symbols(&picture).iter().map(|s| s.kind).collect();
        assert_eq!(kinds, want, "{first:?}");
        for (new, old) in symbols(&picture).iter().zip(symbols(&before)) {
            assert_eq!(
                (new.place, new.heading, new.tone),
                (old.place, old.heading, old.tone)
            );
        }
    }
    let out = joined(vec![to(MAN, State::Unconscious, OUT)], vec![]);
    assert_eq!(symbols(&out)[0].state, State::Unconscious);
}

#[test]
fn signs_stand_side_by_side_at_most_three() {
    let with = |signs: [SymbolName; 2]| {
        let signs = signs.map(|name| (name, Tone::Plain)).to_vec();
        vec![Change {
            signs,
            ..change(MAN)
        }]
    };
    let picture = joined(with([RADIO, MEDIC]), with([OUT, RADIO]));
    let names: Vec<SymbolName> = picture.signs(MAN).iter().map(|(name, _)| *name).collect();
    assert_eq!(names, [RADIO, MEDIC, OUT]);
}

#[test]
fn dim_wins_over_strong() {
    let with = |stress| {
        vec![Change {
            stress,
            ..change(MAN)
        }]
    };
    let strong = joined(with(Stress::Strong), vec![]);
    assert!(strong.is_strong(MAN));
    for picture in [
        joined(with(Stress::Strong), with(Stress::Dim)),
        joined(with(Stress::Dim), with(Stress::Strong)),
    ] {
        assert!(!picture.is_strong(MAN));
        let strengths: Vec<Share> = symbols(&picture).iter().map(|s| s.strength).collect();
        assert_eq!(strengths, [Share::new(0.35), Share::FULL]);
    }
}

#[test]
fn a_change_for_an_absent_thing_does_nothing() {
    let absent = Change {
        symbol: Some((State::Dead, OUT)),
        signs: vec![(RADIO, Tone::Bad)],
        stress: Stress::Strong,
        ..change(ThingId::Man(3))
    };
    assert_eq!(joined(vec![absent], vec![]), joined(vec![], vec![]));
}

#[test]
fn a_plugin_that_fails_leaves_the_others() {
    let parts = vec![
        Part {
            plugin: "core",
            layers: Ok(vec![men()]),
            changes: Vec::new(),
        },
        Part {
            plugin: "a",
            layers: Err(LayerError::NotANumber { id: "x" }),
            changes: vec![Change {
                stress: Stress::Strong,
                ..change(MAN)
            }],
        },
    ];
    let picture = Picture::join(parts, &SymbolBook::default(), None);
    assert_eq!(symbols(&picture).len(), 2);
    assert!(!picture.is_strong(MAN));
    let plugins: Vec<&str> = picture.problems().iter().map(|p| p.plugin).collect();
    assert_eq!(plugins, ["a"]);
}

#[test]
fn a_symbol_the_build_does_not_have_is_named_and_changes_nothing() {
    let gone = Change {
        symbol: Some((State::Dead, SymbolName::new("a.gone"))),
        ..change(MAN)
    };
    let picture = joined(vec![gone.clone(), gone], vec![]);
    assert_eq!(symbols(&picture)[0].kind, SymbolKind::Man);
    let [problem] = picture.problems() else {
        panic!("want one problem, got {:?}", picture.problems());
    };
    assert_eq!(problem.plugin, "a");
    assert!(problem.why.contains("a.gone"));
}
