//! The push batch (SQF to extension): SQF array
//! text from `push` to frames of raw man states and rows of `core.*` and plugin tables.
//! `docs/format.md`, "Push batch (SQF → extension)", is its description.
//!
//! ```text
//! batch  = [t, [frame, ...], [record, ...]]
//! frame  = [t, [state, ...]]          every man's raw state at one tick
//!        | [t, [state, ...], true]    a death: every state is a sample
//! state  = [u, [x, y, z], h, anim, upos, dmg, veh, [vx, vy, vz]]
//! record = [kind, t, value, ...]      a core table's row: its columns in order
//!        | [table_id, [t, value, ...]]  a registered plugin table's row
//! ```
//!
//! Every `t` is milliseconds of mission time, a number or a decimal string (`toFixed 0`: `str`
//! writes six significant digits, so a number past 999999 ms loses its last digits).

use hotwash_format::{Column, TableDef, Ty};
use hotwash_writer::{Row, Value};

use crate::capture::{heading, unit_pos, Frame, State};
use crate::sqf::{self, Value as Sqf};

/// A batch that is not `[t, [frame, ...], [record, ...]]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchError(pub String);

impl std::fmt::Display for BatchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "bad batch: {}", self.0)
    }
}

/// One record of a batch, not yet read against its table.
#[derive(Debug, Clone, PartialEq)]
pub enum Record {
    /// `[kind, t, value, ...]`: a core table's row (the items after the kind).
    Core {
        /// The kind (`unit`, `veh`, `wps`, ...).
        kind: String,
        /// The values, `t` first.
        items: Vec<Sqf>,
    },
    /// `[table_id, [t, value, ...]]`: a plugin table's row.
    Plugin {
        /// The id `register` returned.
        id: u32,
        /// The values, `t` first.
        values: Vec<Sqf>,
    },
}

/// A batch's frames and records, and what in it did not read.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Parsed {
    /// The batch's `t`.
    pub t: i64,
    /// The records, in the batch's order (written before the frames' samples, so a man's
    /// `unit` row comes before his first sample).
    pub records: Vec<Record>,
    /// The frames, in the batch's order, each with the states that read.
    pub frames: Vec<Frame>,
    /// Why each skipped frame, state or record was skipped.
    pub bad: Vec<String>,
}

/// The frames and records of one batch.
///
/// # Errors
/// [`BatchError`] when the text is not a batch; a bad frame, state or record only lands in
/// [`Parsed::bad`].
pub fn parse(text: &str) -> Result<Parsed, BatchError> {
    let top = sqf::parse_lenient(text).map_err(|e| BatchError(e.0))?;
    let Sqf::Array(parts) = top else {
        return Err(BatchError("not an array".into()));
    };
    let mut parts = parts.into_iter();
    let (Some(t), Some(Sqf::Array(frames)), Some(Sqf::Array(records)), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(BatchError("not [t, frames, records]".into()));
    };
    let t = time(&t).map_err(BatchError)?;
    let mut out = Parsed {
        t,
        records: Vec::with_capacity(records.len()),
        frames: Vec::with_capacity(frames.len()),
        bad: Vec::new(),
    };
    for r in records {
        match record(r) {
            Ok(r) => out.records.push(r),
            Err(why) => out.bad.push(why),
        }
    }
    for f in frames {
        match frame(f, &mut out.bad) {
            Ok(f) => out.frames.push(f),
            Err(why) => out.bad.push(format!("frame: {why}")),
        }
    }
    Ok(out)
}

/// `v` rounded to a whole number; `None` when not finite or beyond ±2^62.
#[allow(clippy::cast_possible_truncation)]
fn whole(v: f64) -> Option<i64> {
    const LIMIT: f64 = 4.611_686_018_427_388e18;
    (v.is_finite() && v.abs() < LIMIT).then(|| v.round() as i64)
}

/// A time: milliseconds as a number or a decimal string.
pub(crate) fn time(v: &Sqf) -> Result<i64, String> {
    let bad = || format!("time {v:?} is not ms");
    match v {
        Sqf::Number(n) => whole(*n).ok_or_else(bad),
        Sqf::String(s) => s
            .trim()
            .parse::<i64>()
            .ok()
            .or_else(|| s.trim().parse::<f64>().ok().and_then(whole))
            .ok_or_else(bad),
        _ => Err(bad()),
    }
}

fn number(v: &Sqf) -> Result<f64, String> {
    match v {
        Sqf::Number(n) if n.is_finite() => Ok(*n),
        Sqf::Number(_) => Err("a number is not finite".into()),
        other => Err(format!("{other:?} is not a number")),
    }
}

/// A finite number that fits an f32 finitely.
#[allow(clippy::cast_possible_truncation)]
fn f32_of(v: &Sqf) -> Result<f32, String> {
    let n = number(v)? as f32;
    if n.is_finite() {
        Ok(n)
    } else {
        Err("a number is not finite".into())
    }
}

/// A whole number 0 to 2^32 - 1.
pub(crate) fn u32_of(v: &Sqf) -> Result<u32, String> {
    let n = number(v)?;
    if n.fract() != 0.0 {
        return Err(format!("{n} is not a whole number"));
    }
    whole(n)
        .and_then(|i| u32::try_from(i).ok())
        .ok_or_else(|| format!("{n} is not an id or count"))
}

pub(crate) fn text(v: &Sqf) -> Result<&str, String> {
    match v {
        Sqf::String(s) => Ok(s),
        other => Err(format!("{other:?} is not a string")),
    }
}

/// `[u, [x, y, z], h, anim, upos, dmg, veh, [vx, vy, vz]]`
#[expect(
    clippy::many_single_char_names,
    reason = "the names follow the SQF array above"
)]
fn state(v: Sqf) -> Result<State, String> {
    let Sqf::Array(items) = v else {
        return Err("not an array".into());
    };
    let [u, Sqf::Array(pos), h, anim, upos, dmg, veh, Sqf::Array(vel)] =
        <[Sqf; 8]>::try_from(items).map_err(|i| format!("{} items, want 8", i.len()))?
    else {
        return Err("position or velocity not an array".into());
    };
    let [x, y, z] = <[Sqf; 3]>::try_from(pos).map_err(|_| "position not [x, y, z]")?;
    let [vx, vy, _] = <[Sqf; 3]>::try_from(vel).map_err(|_| "velocity not [x, y, z]")?;
    let upos = text(&upos)?;
    Ok(State {
        u: u32_of(&u)?,
        x: f32_of(&x)?,
        y: f32_of(&y)?,
        z: f32_of(&z)?,
        h: f32_of(&h)?,
        anim: text(&anim)?.to_owned(),
        o: unit_pos(upos).ok_or_else(|| format!("unitPos {upos:?}"))?,
        d: f32_of(&dmg)?,
        veh: u32_of(&veh)?,
        vx: f32_of(&vx)?,
        vy: f32_of(&vy)?,
    })
}

/// `[t, [state, ...]]` or `[t, [state, ...], true]`; a state that does not read is skipped and
/// said why in `bad`.
fn frame(v: Sqf, bad: &mut Vec<String>) -> Result<Frame, String> {
    let Sqf::Array(items) = v else {
        return Err("not an array".into());
    };
    let mut items = items.into_iter();
    let (Some(t), Some(Sqf::Array(states)), all) = (items.next(), items.next(), items.next())
    else {
        return Err("not [t, states]".into());
    };
    let all = match all {
        None | Some(Sqf::Bool(false)) => false,
        Some(Sqf::Bool(true)) => true,
        Some(other) => return Err(format!("{other:?} is no death flag")),
    };
    if items.next().is_some() {
        return Err("more than [t, states, all]".into());
    }
    let mut out = Frame {
        t: time(&t)?,
        all,
        states: Vec::with_capacity(states.len()),
    };
    for s in states {
        match state(s) {
            Ok(s) => out.states.push(s),
            Err(why) => bad.push(format!("state: {why}")),
        }
    }
    Ok(out)
}

fn record(v: Sqf) -> Result<Record, String> {
    let Sqf::Array(mut items) = v else {
        return Err("record not an array".into());
    };
    match items.first() {
        Some(Sqf::String(kind)) => {
            let kind = kind.clone();
            items.remove(0);
            Ok(Record::Core { kind, items })
        }
        Some(Sqf::Number(_)) => {
            let id = u32_of(&items[0]).map_err(|e| format!("plugin record: {e}"))?;
            match <[Sqf; 2]>::try_from(items) {
                Ok([_, Sqf::Array(values)]) => Ok(Record::Plugin { id, values }),
                _ => Err(format!("plugin record {id}: not [table_id, [values]]")),
            }
        }
        _ => Err("record without a kind or table id".into()),
    }
}

/// The core table a record kind writes to: `core.<kind>`, with the short names `veh`,
/// `obj` and `wps`; `None` for an unknown kind and for `s` (from frames) and `end` (at stop).
#[must_use]
pub fn core_table(kind: &str) -> Option<String> {
    let kind = match kind {
        "veh" => "vehicle",
        "obj" => "object",
        "wps" => "waypoints",
        "s" | "end" => return None,
        k => k,
    };
    let name = format!("core.{kind}");
    hotwash_format::core_tables()
        .iter()
        .any(|t| t.name == name)
        .then_some(name)
}

/// The rows of a core record of `kind` for its table `def`: one, but one per waypoint for
/// `wps` (`[t, g, [[x, y, type, beh, speed, radius], ...]]`), and a mark's free fields as
/// `[[key, value], ...]` pairs.
///
/// # Errors
/// Why the record does not fit its table.
pub fn core_rows(kind: &str, items: Vec<Sqf>, def: &TableDef) -> Result<Vec<Row>, String> {
    let rows = match kind {
        "wps" | "waypoints" => {
            let [t, g, Sqf::Array(list)] =
                <[Sqf; 3]>::try_from(items).map_err(|_| "not [t, g, list]")?
            else {
                return Err("waypoints not a list".into());
            };
            list.into_iter()
                .enumerate()
                .map(|(i, wp)| {
                    let Sqf::Array(wp) = wp else {
                        return Err("waypoint not an array".into());
                    };
                    #[allow(clippy::cast_precision_loss)]
                    let mut values = vec![t.clone(), g.clone(), Sqf::Number(i as f64)];
                    values.extend(wp);
                    row(def, values)
                })
                .collect::<Result<_, _>>()?
        }
        "mark" => {
            let [t, txt, Sqf::Array(pairs)] =
                <[Sqf; 3]>::try_from(items).map_err(|_| "not [t, text, fields]")?
            else {
                return Err("mark fields not pairs".into());
            };
            let mut fields = serde_json::Map::new();
            for p in pairs {
                let Sqf::Array(kv) = p else {
                    return Err("mark field not [key, value]".into());
                };
                let [Sqf::String(k), v] =
                    <[Sqf; 2]>::try_from(kv).map_err(|_| "mark field not [key, value]")?
                else {
                    return Err("mark field key not a string".into());
                };
                // A free field may not stand in for the record's own keys.
                if !matches!(k.as_str(), "t" | "text") {
                    fields.insert(k, json(&v)?);
                }
            }
            let fields = serde_json::Value::Object(fields).to_string();
            vec![row(def, vec![t, txt, Sqf::String(fields)])?]
        }
        _ => vec![row(def, items)?],
    };
    Ok(rows)
}

/// A row of `def` from its values in column order; trailing nullable columns may be left out
/// (null).
///
/// # Errors
/// Too many values, a missing column that cannot be null, or a value that does not fit.
pub fn row(def: &TableDef, values: Vec<Sqf>) -> Result<Row, String> {
    let cols = &def.columns;
    if values.len() > cols.len() {
        return Err(format!(
            "{}: {} values for {} columns",
            def.name,
            values.len(),
            cols.len()
        ));
    }
    let core = def.plugin == "core";
    let mut values = values.into_iter();
    cols.iter()
        .map(|c| {
            let v = values.next().unwrap_or(Sqf::Null);
            cell(c, &v, core).map_err(|e| format!("{}.{}: {e}", def.name, c.name))
        })
        .collect()
}

/// One value for column `c`; a core table's `side`, `h`, `crew` and `why` are read as the
/// contract describes them.
fn cell(c: &Column, v: &Sqf, core: bool) -> Result<Value, String> {
    if matches!(v, Sqf::Null) {
        return if c.nullable {
            Ok(Value::Null)
        } else {
            Err("null in a column that cannot be null".into())
        };
    }
    Ok(match (c.ty, v) {
        (Ty::I64, v) => Value::I64(time(v)?),
        (Ty::U32, v) if core && c.name == "h" => {
            Value::U32(heading(number(v)?).ok_or("heading not finite")?)
        }
        (Ty::U32, v) => Value::U32(u32_of(v)?),
        (Ty::F32, v) => Value::F32(f32_of(v)?),
        (Ty::F64, v) => Value::F64(number(v)?),
        (Ty::Bool, Sqf::Bool(b)) => Value::Bool(*b),
        (Ty::Str, Sqf::String(s)) if core && c.name == "side" => Value::Str(side(s)),
        (Ty::Str, Sqf::String(s)) if core && c.name == "why" => match s.as_str() {
            "deleted" | "destroyed" => Value::Str(s.clone()),
            other => return Err(format!("{other:?} is not deleted or destroyed")),
        },
        (Ty::Str, Sqf::String(s)) => Value::Str(s.clone()),
        (Ty::Json, Sqf::Array(crew)) if core && c.name == "crew" => Value::Json(crew_json(crew)?),
        (Ty::Json, Sqf::String(s)) => {
            serde_json::from_str::<serde_json::Value>(s).map_err(|e| format!("JSON text: {e}"))?;
            Value::Json(s.clone())
        }
        (Ty::Json, v) => Value::Json(json(v)?.to_string()),
        (Ty::ListF32, Sqf::Array(a)) => {
            Value::ListF32(a.iter().map(f32_of).collect::<Result<_, _>>()?)
        }
        (Ty::ListU32, Sqf::Array(a)) => {
            Value::ListU32(a.iter().map(u32_of).collect::<Result<_, _>>()?)
        }
        (ty, v) => return Err(format!("{v:?} is not {ty:?}")),
    })
}

/// A side as the contract writes it: `west`, `east`, `guer`, `civ`, else `unknown`.
fn side(s: &str) -> String {
    ["west", "east", "guer", "civ"]
        .into_iter()
        .find(|k| k.eq_ignore_ascii_case(s))
        .unwrap_or("unknown")
        .to_owned()
}

/// `[[u, role], ...]` as JSON, the role lowercase and one of `fullCrew`'s.
fn crew_json(crew: &[Sqf]) -> Result<String, String> {
    let list = crew
        .iter()
        .map(|m| {
            let Sqf::Array(m) = m else {
                return Err("crew member not [u, role]".to_owned());
            };
            let [u, role] = m.as_slice() else {
                return Err("crew member not [u, role]".to_owned());
            };
            let role = text(role)?.to_ascii_lowercase();
            if !["driver", "gunner", "commander", "turret", "cargo"].contains(&role.as_str()) {
                return Err(format!("crew role {role:?}"));
            }
            Ok(serde_json::json!([u32_of(u)?, role]))
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(serde_json::Value::Array(list).to_string())
}

/// An SQF value as JSON: whole numbers as integers; nil as null; not finite refused.
fn json(v: &Sqf) -> Result<serde_json::Value, String> {
    const EXACT: f64 = 9_007_199_254_740_992.0;
    Ok(match v {
        Sqf::Null => serde_json::Value::Null,
        Sqf::Bool(b) => serde_json::Value::Bool(*b),
        Sqf::Number(n) => {
            let n = number(&Sqf::Number(*n))?;
            match whole(n) {
                Some(i) if n.fract() == 0.0 && n.abs() <= EXACT => i.into(),
                _ => serde_json::Number::from_f64(n)
                    .map(serde_json::Value::Number)
                    .ok_or("a number is not finite")?,
            }
        }
        Sqf::String(s) => serde_json::Value::String(s.clone()),
        Sqf::Array(a) => serde_json::Value::Array(a.iter().map(json).collect::<Result<_, _>>()?),
        Sqf::Bad(w) => {
            return Err(format!(
                "{w:?} is no value (an object, group, side or code?)"
            ))
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn def(name: &str) -> TableDef {
        hotwash_format::core_tables()
            .into_iter()
            .find(|t| t.name == name)
            .unwrap()
    }

    fn rows(rec: &str) -> Result<Vec<Row>, String> {
        let p = parse(&format!("[5000,[],[{rec}]]")).unwrap();
        assert!(p.bad.is_empty(), "{:?}", p.bad);
        let Some(Record::Core { kind, items }) = p.records.into_iter().next() else {
            panic!("no core record")
        };
        core_rows(&kind, items, &def(&core_table(&kind).unwrap()))
    }

    #[test]
    fn a_frame_is_the_states_of_one_tick() {
        let p = parse(
            r#"[5000,[[4750,[[3,[4096.12,4100.5,0.01],271.4,"aadjpknlmstpsraswrfldleft","MIDDLE",0.25,0,[-1.25,0.5,0.1]]]]],[]]"#,
        )
        .unwrap();
        assert!(p.bad.is_empty(), "{:?}", p.bad);
        assert_eq!(
            p.frames,
            [Frame {
                t: 4750,
                all: false,
                states: vec![State {
                    u: 3,
                    x: 4096.12,
                    y: 4100.5,
                    z: 0.01,
                    h: 271.4,
                    anim: "aadjpknlmstpsraswrfldleft".into(),
                    o: 2,
                    d: 0.25,
                    veh: 0,
                    vx: -1.25,
                    vy: 0.5,
                }],
            }]
        );
    }

    #[test]
    fn a_death_frame_is_flagged_and_times_keep_every_millisecond() {
        let p = parse(
            r#"["1234567",[["1234321",[[1,[1,2,0],360,"","Auto",1,0,[0,0,0]]],true],["1234500",[]]],[]]"#,
        )
        .unwrap();
        assert!(p.bad.is_empty(), "{:?}", p.bad);
        assert_eq!(p.t, 1_234_567);
        let f: Vec<(i64, bool, usize)> = p
            .frames
            .iter()
            .map(|f| (f.t, f.all, f.states.len()))
            .collect();
        assert_eq!(f, [(1_234_321, true, 1), (1_234_500, false, 0)]);
    }

    #[test]
    fn a_unit_record_is_a_core_unit_row_with_the_side_lowercase() {
        let r =
            rows(r#"["unit",4000,1,2,"WEST","B_Soldier_TL_F","leader","Miller",false]"#).unwrap();
        assert_eq!(
            r,
            [vec![
                Value::I64(4000),
                Value::U32(1),
                Value::U32(2),
                Value::Str("west".into()),
                Value::Str("B_Soldier_TL_F".into()),
                Value::Str("leader".into()),
                Value::Str("Miller".into()),
                Value::Bool(false),
                Value::Null,
                Value::Null,
            ]]
        );
        assert_eq!(
            rows(r#"["veh",1,25,"X","LOGIC"]"#).unwrap()[0][3],
            Value::Str("unknown".into())
        );
    }

    #[test]
    fn a_vehicle_sample_rounds_its_heading_and_lowers_its_crew() {
        let r =
            rows(r#"["vs",4500,25,2290.5,990.75,0,359.6,0.1,8.5,0,[[3,"driver"],[4,"Gunner"]]]"#)
                .unwrap();
        assert_eq!(r[0][5], Value::U32(0));
        assert_eq!(
            r[0][9],
            Value::Json(r#"[[3,"driver"],[4,"gunner"]]"#.into())
        );
        assert!(rows(r#"["vs",4500,25,0,0,0,0,0,0,0,[[3,"pilot"]]]"#).is_err());
    }

    #[test]
    fn waypoints_are_a_row_each_and_a_mark_keeps_its_fields_as_json() {
        let r = rows(
            r#"["wps",4000,3,[[2400,1200,"MOVE","AWARE","NORMAL",20],[2300,1000,"SAD","COMBAT","FULL",0]]]"#,
        )
        .unwrap();
        assert_eq!(r.len(), 2);
        assert_eq!(
            (&r[1][2], &r[1][5]),
            (&Value::U32(1), &Value::Str("SAD".into()))
        );
        assert_eq!(rows(r#"["wps",4000,3,[]]"#).unwrap(), Vec::<Row>::new());
        let r = rows(r#"["mark",4000,"lean",[["u",12],["t",1],["anim","Aadj"]]]"#).unwrap();
        assert_eq!(r[0][2], Value::Json(r#"{"anim":"Aadj","u":12}"#.into()));
        let r = rows(r#"["obj",0,1,"X",false,[[1,2],[3,2.5],[3,4],[1,4]],5,7.5]"#).unwrap();
        assert_eq!(r[0][4], Value::Json("[[1,2],[3,2.5],[3,4],[1,4]]".into()));
    }

    #[test]
    fn a_record_that_does_not_fit_is_refused() {
        assert!(rows(r#"["hit",4260,2,7,0.35,nan]"#).is_err());
        assert!(rows(r#"["hit",4260,2]"#).is_err(), "a missing column");
        assert!(rows(r#"["kill",4300,2,7,7,1,2,3]"#).is_err(), "too many");
        assert!(rows(r#"["objgone",31000,1,"gone"]"#).is_err());
        assert!(rows(r#"["kill",4300,2.5,7,7]"#).is_err(), "not an id");
        assert_eq!(core_table("s"), None);
        assert_eq!(core_table("end"), None);
        assert_eq!(core_table("know"), None);
        assert_eq!(core_table("marker").as_deref(), Some("core.marker"));
    }

    #[test]
    fn a_plugin_record_is_its_id_and_values() {
        let p = parse(r#"[1,[],[[3,["10",1]],[3,1],["kind"]]]"#).unwrap();
        assert_eq!(
            p.records,
            [
                Record::Plugin {
                    id: 3,
                    values: vec![Sqf::String("10".into()), Sqf::Number(1.0)]
                },
                Record::Core {
                    kind: "kind".into(),
                    items: vec![]
                }
            ]
        );
        assert_eq!(p.bad.len(), 1, "{:?}", p.bad);
    }

    #[test]
    fn a_bad_frame_state_or_record_is_skipped_and_said_why() {
        let p = parse(
            r#"[5000,[[4750,[[1,[1,1,0],0,"","sideways",0,0,[0,0,0]],[2,[1,1,0],0,"","Auto",0,0,[0,0,0]]]],[4750,[],"dead"],7],[[],"x"]]"#,
        )
        .unwrap();
        let men: Vec<Vec<u32>> = p
            .frames
            .iter()
            .map(|f| f.states.iter().map(|s| s.u).collect())
            .collect();
        assert_eq!(men, [[2]]);
        assert_eq!(p.bad.len(), 5, "{:?}", p.bad);
        assert!(p.bad.iter().any(|b| b.contains("sideways")), "{:?}", p.bad);
        assert!(
            p.bad.iter().any(|b| b.contains("death flag")),
            "{:?}",
            p.bad
        );
    }

    #[test]
    fn a_record_with_a_value_str_cannot_write_back_is_skipped_alone() {
        // str of an object, a group, a side, code and a namespace: not SQF values the reader
        // knows; each spoils only its own record, the frame and the good records are kept.
        let p = parse(
            r#"[5000,[[4750,[[2,[1,1,0],0,"","Auto",0,0,[0,0,0]]]]],[[3,["5000",B Alpha 1-1:1]],["unit",4000,1,2,"WEST","B","r","N",false],[3,["5000",B Alpha 1-1]],[3,["5000",WEST]],[3,["5000",{hint "a]"; [1, 2]}]],[3,[Namespace]],[3,["5000",1]]]]"#,
        )
        .unwrap();
        assert_eq!(p.frames.len(), 1);
        assert_eq!(p.frames[0].states.len(), 1);
        assert_eq!(p.records.len(), 7, "{:?}", p.records);
        let unit = p.records.iter().find_map(|r| match r {
            Record::Core { kind, items } => Some((kind.clone(), items.clone())),
            Record::Plugin { .. } => None,
        });
        let (kind, items) = unit.unwrap();
        assert!(core_rows(&kind, items, &def("core.unit")).is_ok());
        let plugin = hotwash_format::TableDef {
            name: "demo.x".into(),
            plugin: "demo".into(),
            version: hotwash_format::Version { major: 1, minor: 0 },
            columns: vec![
                Column {
                    name: "t".into(),
                    ty: Ty::I64,
                    nullable: false,
                },
                Column {
                    name: "v".into(),
                    ty: Ty::Json,
                    nullable: true,
                },
            ],
            timed: true,
        };
        let rows: Vec<Result<Row, String>> = p
            .records
            .into_iter()
            .filter_map(|r| match r {
                Record::Plugin { values, .. } => Some(row(&plugin, values)),
                Record::Core { .. } => None,
            })
            .collect();
        assert_eq!(rows.iter().filter(|r| r.is_ok()).count(), 1, "{rows:?}");
        assert_eq!(rows.len(), 6);
    }

    #[test]
    fn text_that_is_no_batch_is_an_error() {
        assert!(parse("").is_err());
        assert!(parse("[1,2]").is_err());
        assert!(parse("[1,[],[]").is_err());
        assert!(parse(r#"["soon",[],[]]"#).is_err());
        assert_eq!(parse("[1,[],[]]").unwrap().frames, []);
    }
}
