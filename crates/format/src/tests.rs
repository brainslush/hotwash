use std::path::Path;
use std::sync::Arc;

use arrow_array::{Array, ArrayRef, Int64Array, RecordBatch};

use crate::{
    core_tables, migrate, Column, FormatError, Registry, TableDef, Ty, Version, FORMAT_VERSION,
};

fn ty_name(ty: Ty) -> &'static str {
    match ty {
        Ty::I64 => "I64",
        Ty::U32 => "U32",
        Ty::F32 => "F32",
        Ty::F64 => "F64",
        Ty::Bool => "Bool",
        Ty::Str => "Str",
        Ty::ListF32 => "ListF32",
        Ty::ListU32 => "ListU32",
        Ty::Json => "Json",
    }
}

/// The table blocks of `docs/format.md`: `### <name>` then a markdown table of
/// `name | type | nullable | unit | meaning`.
type Cols = Vec<(String, String, bool)>;

fn parse_doc(text: &str) -> Vec<(String, Cols)> {
    let mut out: Vec<(String, Cols)> = Vec::new();
    for line in text.lines() {
        if let Some(name) = line.strip_prefix("### ") {
            // Only `<plugin>.<kind>` headings are table blocks (`run.json` is not).
            if name.contains('.')
                && !std::path::Path::new(name)
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("json"))
            {
                out.push((name.trim().to_string(), Vec::new()));
            } else {
                out.push((String::new(), Vec::new()));
            }
        } else if line.starts_with('|') {
            let Some((_, cols)) = out.last_mut() else {
                continue;
            };
            let cells: Vec<&str> = line.trim_matches('|').split('|').map(str::trim).collect();
            if cells.len() < 5 || cells[1] == "type" || cells[0].starts_with('-') {
                continue;
            }
            cols.push((
                cells[0].to_string(),
                cells[1].to_string(),
                cells[2] == "yes",
            ));
        }
    }
    out
}

#[test]
fn core_tables_match_the_contract() {
    let text = include_str!("../../../docs/format.md");
    let doc: Vec<_> = parse_doc(text)
        .into_iter()
        .filter(|(n, _)| !n.is_empty())
        .collect();
    let defs = core_tables();
    let doc_names: Vec<&str> = doc.iter().map(|(n, _)| n.as_str()).collect();
    let def_names: Vec<&str> = defs.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(doc_names, def_names);
    for (def, (_, cols)) in defs.iter().zip(&doc) {
        let have: Cols = def
            .columns
            .iter()
            .map(|c| (c.name.clone(), ty_name(c.ty).to_string(), c.nullable))
            .collect();
        assert_eq!(&have, cols, "{}", def.name);
        def.validate_name().unwrap();
        assert_eq!(def.plugin, "core");
        assert_eq!(def.version, FORMAT_VERSION);
        assert_eq!(def.arrow_schema().fields().len(), def.columns.len());
    }
    assert_eq!(defs.len(), 23);
}

#[test]
fn timed_tables_have_t_first_and_the_client_columns() {
    for def in core_tables() {
        assert!(def.timed, "{}", def.name);
        assert_eq!(def.columns[0].name, "t");
        assert_eq!(def.columns[0].ty, Ty::I64);
        let n = def.columns.len();
        assert_eq!(def.columns[n - 2].name, "src");
        assert!(def.columns[n - 2].nullable);
        assert_eq!(def.columns[n - 1].name, "arrived");
        assert!(def.columns[n - 1].nullable);
    }
}

fn def(name: &str) -> TableDef {
    TableDef {
        name: name.into(),
        plugin: "ace".into(),
        version: Version { major: 1, minor: 0 },
        columns: vec![],
        timed: false,
    }
}

#[test]
fn names_are_namespaced() {
    assert!(def("wound").validate_name().is_err());
    assert!(def("ace.wound").validate_name().is_ok());
    assert!(def("Ace.wound").validate_name().is_err());
    assert!(def("ace.wo-und").validate_name().is_err());
    assert!(def("ace.").validate_name().is_err());
    assert!(def("ace.a.b").validate_name().is_err());
}

#[test]
fn the_registry_keeps_plugins_in_their_namespace() {
    let mut reg = Registry::with_core();
    let mut d = def("ace.wound");
    reg.register(d.clone()).unwrap();
    assert!(reg.register(d.clone()).is_err(), "twice");
    d.name = "example.pick".into();
    assert!(reg.register(d.clone()).is_err(), "name outside the plugin");
    d.plugin = "core".into();
    d.name = "core.extra".into();
    assert!(reg.register(d).is_err(), "core is reserved");
    assert!(reg.get("core.kill").is_some());
    assert!(reg.get("ace.wound").is_some());
}

fn run_dir(format: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("run.json"),
        format!(r#"{{"format": "{format}", "run": "x"}}"#),
    )
    .unwrap();
    dir
}

#[test]
fn a_newer_major_is_refused() {
    let dir = run_dir("2.0");
    assert!(matches!(
        migrate(dir.path()),
        Err(FormatError::Newer { .. })
    ));
}

#[test]
fn the_current_and_an_older_minor_pass() {
    let m = migrate(run_dir("1.0").path()).unwrap();
    assert_eq!(m.from, Version { major: 1, minor: 0 });
    assert_eq!(m.to, FORMAT_VERSION);
    assert!(migrate(run_dir("0.9").path()).is_ok());
}

#[test]
fn a_missing_or_bad_run_json_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    assert!(matches!(migrate(dir.path()), Err(FormatError::Io(_))));
    std::fs::write(dir.path().join("run.json"), "{}").unwrap();
    assert!(matches!(migrate(dir.path()), Err(FormatError::Run(_))));
    assert!(matches!(
        migrate(run_dir("one").path()),
        Err(FormatError::Run(_))
    ));
    let _: &Path = dir.path();
}

#[test]
fn minor_columns_fill_defaults() {
    let v10 = TableDef {
        name: "ace.wound".into(),
        plugin: "ace".into(),
        version: Version { major: 1, minor: 0 },
        columns: vec![Column {
            name: "t".into(),
            ty: Ty::I64,
            nullable: false,
        }],
        timed: true,
    };
    let mut v11 = v10.clone();
    v11.version.minor = 1;
    v11.columns.push(Column {
        name: "part".into(),
        ty: Ty::Str,
        nullable: true,
    });
    let batch = RecordBatch::try_new(
        v10.arrow_schema(),
        vec![Arc::new(Int64Array::from(vec![1, 2, 3])) as ArrayRef],
    )
    .unwrap();
    let read = v11.read_batch(&batch).unwrap();
    assert_eq!(read.schema(), v11.arrow_schema());
    assert_eq!(read.num_rows(), 3);
    assert_eq!(read.column(1).null_count(), 3);
    // A new column that is not nullable has no default: refused.
    v11.columns[1].nullable = false;
    assert!(v11.read_batch(&batch).is_err());
}

#[test]
fn json_is_a_utf8_column() {
    assert_eq!(Ty::Json.data_type(), arrow_schema::DataType::Utf8);
}
