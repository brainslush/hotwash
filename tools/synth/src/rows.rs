//! Rows of a made-up run, and the run made of them.

use std::path::{Path, PathBuf};

use hotwash_format::{core_tables, TableDef};
use hotwash_writer::{EndReason, Row, RunMeta, RunWriter, TableId, Value, WriteError, WriterOpts};

/// Rows by table and time; the writer gets them sorted.
#[derive(Default)]
pub(crate) struct Rows(Vec<(i64, &'static str, Row)>);

impl Rows {
    /// Adds a row; `t` in seconds goes first, the columns `src` and `arrived` are empty.
    pub(crate) fn add(
        &mut self,
        table: &'static str,
        t: f64,
        values: impl IntoIterator<Item = Value>,
    ) {
        #[expect(clippy::cast_possible_truncation, reason = "a few minutes")]
        let ms = (t * 1000.0).round() as i64;
        let mut row = vec![Value::I64(ms)];
        row.extend(values);
        row.extend([Value::Null, Value::Null]);
        self.0.push((ms, table, row));
    }

    pub(crate) fn man(&mut self, id: u32, group: u32, side: &str, name: &str, is_player: bool) {
        let role = if is_player { "Leader" } else { "Rifleman" };
        let values = [
            Value::U32(id),
            Value::U32(group),
            text(side),
            text("Made_Up_Man_F"),
            text(role),
            text(name),
            Value::Bool(is_player),
        ];
        self.add("core.unit", 0.0, values);
        let join = [Value::U32(id), Value::U32(group), text("join")];
        self.add("core.member", 0.0, join);
    }

    /// A sample of a man; `speed` is in m/s to the east and north.
    pub(crate) fn sample(
        &mut self,
        t: f64,
        id: u32,
        [x, y]: [f32; 2],
        heading: u32,
        speed: [f32; 2],
        veh: u32,
    ) {
        let values = [
            Value::U32(id),
            Value::F32(x),
            Value::F32(y),
            Value::F32(0.0),
            Value::U32(heading),
            Value::U32(1),
            Value::U32(0),
            Value::U32(0),
            Value::F32(0.0),
            Value::U32(veh),
            Value::F32(speed[0]),
            Value::F32(speed[1]),
        ];
        self.add("core.s", t, values);
    }

    pub(crate) fn group(&mut self, id: u32, side: &str, callsign: &str) {
        let values = [Value::U32(id), text(callsign), text(side), text(callsign)];
        self.add("core.group", 0.0, values);
    }

    /// Writes them as a finished run; `own` are the tables besides those of the recorder.
    pub(crate) fn write(
        mut self,
        runs: &Path,
        name: &str,
        meta: &RunMeta,
        own: impl IntoIterator<Item = TableDef>,
        end_s: i64,
    ) -> Result<PathBuf, WriteError> {
        let mut writer = RunWriter::create(runs, name, meta, WriterOpts::default())?;
        let mut tables: Vec<(String, TableId)> = Vec::new();
        for def in core_tables().into_iter().chain(own) {
            let name = def.name.clone();
            tables.push((name, writer.register(def)?));
        }
        // Stable, so rows of one time stay in the order they were added.
        self.0.sort_by_key(|(t, ..)| *t);
        for (_, name, row) in self.0 {
            let table = tables.iter().find(|(known, _)| known == name);
            let (_, id) = table.ok_or_else(|| WriteError::Row(format!("no table {name}")))?;
            writer.push(*id, row)?;
        }
        writer.tick(end_s * 1000)?;
        writer.finish(EndReason::Stop)
    }
}

pub(crate) fn text(text: &str) -> Value {
    Value::Str(text.into())
}
