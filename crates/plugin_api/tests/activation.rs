//! When a plugin is on for a run.
#![expect(clippy::unwrap_used, reason = "tests: a panic is the failure")]

use std::collections::BTreeMap;

use hotwash_plugin_api::view_core::SampleGap;
use hotwash_plugin_api::{
    activate, Load, Need, Off, Plugin, Read, RunTables, Scene, TableError, Tables,
};

/// A plugin that is only its declarations.
struct Demo {
    reads: &'static [Read],
    derived: &'static [&'static str],
}

impl Plugin for Demo {
    fn name(&self) -> &'static str {
        "demo"
    }
    fn reads(&self) -> &'static [Read] {
        self.reads
    }
    fn derived(&self) -> &'static [&'static str] {
        self.derived
    }
    fn scene(&self, _: &Tables, _: SampleGap) -> Result<Box<dyn Scene>, TableError> {
        Err(TableError::Missing {
            table: "demo.ping".into(),
        })
    }
}

const fn read(table: &'static str, need: Need) -> Read {
    Read {
        table,
        major: 1,
        min_minor: 2,
        need,
        load: Load::Whole,
    }
}

/// A run with files for these tables and the plugin `demo` in this version, "" for not listed.
fn run(tables: &[&str], version: &str) -> RunTables {
    let demo = (!version.is_empty()).then(|| ("demo".to_owned(), version.parse().unwrap()));
    RunTables::new(
        tables.iter().map(|t| (*t).to_owned()),
        &demo.into_iter().collect::<BTreeMap<_, _>>(),
    )
}

#[test]
fn a_plugin_is_on_when_the_run_lists_its_tables_plugin() {
    const MUST: &[Read] = &[read("demo.ping", Need::Must)];
    const MAY: &[Read] = &[read("demo.ping", Need::May)];
    const OWN: &[Read] = &[read("demo.per_minute", Need::Must)];
    let missing = Err(Off::Missing { table: "demo.ping" });
    let version = |v: &str| {
        Err(Off::Version {
            table: "demo.ping",
            found: v.parse().unwrap(),
        })
    };
    for (case, reads, tables, found, want) in [
        ("there", MUST, &["demo.ping"][..], "1.2", Ok(1)),
        ("newer minor", MUST, &["demo.ping"], "1.3", Ok(1)),
        ("no rows, so no file", MUST, &[], "1.2", Ok(1)),
        ("not listed", MUST, &[], "", missing),
        ("newer major", MUST, &["demo.ping"], "2.2", version("2.2")),
        ("older minor", MUST, &["demo.ping"], "1.1", version("1.1")),
        ("optional there", MAY, &["demo.ping"], "1.2", Ok(1)),
        ("optional, no rows", MAY, &[], "1.2", Ok(1)),
        ("optional, not listed", MAY, &[], "", Ok(0)),
        (
            "optional, unknown version",
            MAY,
            &["demo.ping"],
            "2.0",
            Ok(0),
        ),
        ("its own derived table", OWN, &[], "1.2", Ok(1)),
    ] {
        let plugin = Demo {
            reads,
            derived: &["demo.per_minute"],
        };
        let got = activate(&plugin, &run(tables, found)).map(|to_load| to_load.len());
        assert_eq!(got, want, "{case}");
    }
}

#[test]
fn a_table_of_a_plugin_the_run_does_not_list_is_not_there() {
    const READS: &[Read] = &[read("other.ping", Need::Must)];
    let plugin = Demo {
        reads: READS,
        derived: &[],
    };
    assert_eq!(
        activate(&plugin, &run(&["other.ping"], "1.2")),
        Err(Off::Missing {
            table: "other.ping"
        })
    );
}

#[test]
fn a_derived_table_has_a_name_of_its_own() {
    for table in ["core.per_minute", "demo", "demo.ping"] {
        let derived: &'static [&'static str] = Box::leak(Box::new([table]));
        let plugin = Demo {
            reads: &[],
            derived,
        };
        assert_eq!(
            activate(&plugin, &run(&["demo.ping"], "1.2")),
            Err(Off::DerivedName { table })
        );
    }
}
