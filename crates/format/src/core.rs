//! The core tables (`docs/format.md` is the contract; a test keeps this in step with it).

use crate::{Column, TableDef, Ty, FORMAT_VERSION};

fn c(name: &str, ty: Ty) -> Column {
    Column {
        name: name.into(),
        ty,
        nullable: false,
    }
}

fn n(name: &str, ty: Ty) -> Column {
    Column {
        name: name.into(),
        ty,
        nullable: true,
    }
}

fn core(kind: &str, columns: &[Column]) -> TableDef {
    TableDef {
        name: format!("core.{kind}"),
        plugin: "core".into(),
        version: FORMAT_VERSION,
        columns: columns.to_vec(),
        timed: true,
    }
}

/// The core tables, in the order of the contract.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "the contract's table list: one entry per table, read top to bottom"
)]
pub fn core_tables() -> Vec<TableDef> {
    vec![
        core(
            "unit",
            &[
                c("t", Ty::I64),
                c("u", Ty::U32),
                c("g", Ty::U32),
                c("side", Ty::Str),
                c("class", Ty::Str),
                c("role", Ty::Str),
                c("name", Ty::Str),
                c("player", Ty::Bool),
                n("src", Ty::U32),
                n("arrived", Ty::I64),
            ],
        ),
        core(
            "group",
            &[
                c("t", Ty::I64),
                c("g", Ty::U32),
                c("key", Ty::Str),
                c("side", Ty::Str),
                c("callsign", Ty::Str),
                n("src", Ty::U32),
                n("arrived", Ty::I64),
            ],
        ),
        core(
            "vehicle",
            &[
                c("t", Ty::I64),
                c("veh", Ty::U32),
                c("class", Ty::Str),
                c("side", Ty::Str),
                n("src", Ty::U32),
                n("arrived", Ty::I64),
            ],
        ),
        core(
            "s",
            &[
                c("t", Ty::I64),
                c("u", Ty::U32),
                c("x", Ty::F32),
                c("y", Ty::F32),
                c("z", Ty::F32),
                c("h", Ty::U32),
                c("p", Ty::U32),
                c("l", Ty::U32),
                c("o", Ty::U32),
                c("d", Ty::F32),
                c("veh", Ty::U32),
                c("vx", Ty::F32),
                c("vy", Ty::F32),
                n("src", Ty::U32),
                n("arrived", Ty::I64),
            ],
        ),
        core(
            "vs",
            &[
                c("t", Ty::I64),
                c("veh", Ty::U32),
                c("x", Ty::F32),
                c("y", Ty::F32),
                c("z", Ty::F32),
                c("h", Ty::U32),
                c("d", Ty::F32),
                c("vx", Ty::F32),
                c("vy", Ty::F32),
                c("crew", Ty::Json),
                n("src", Ty::U32),
                n("arrived", Ty::I64),
            ],
        ),
        core(
            "shot",
            &[
                c("t", Ty::I64),
                c("u", Ty::U32),
                c("weapon", Ty::Str),
                c("ammo", Ty::Str),
                c("x", Ty::F32),
                c("y", Ty::F32),
                c("z", Ty::F32),
                c("az", Ty::F32),
                c("el", Ty::F32),
                n("impact_x", Ty::F32),
                n("impact_y", Ty::F32),
                n("impact_z", Ty::F32),
                n("src", Ty::U32),
                n("arrived", Ty::I64),
            ],
        ),
        core(
            "hit",
            &[
                c("t", Ty::I64),
                c("u", Ty::U32),
                c("by", Ty::U32),
                c("dmg", Ty::F32),
                c("d", Ty::F32),
                n("src", Ty::U32),
                n("arrived", Ty::I64),
            ],
        ),
        core(
            "kill",
            &[
                c("t", Ty::I64),
                c("u", Ty::U32),
                c("killer", Ty::U32),
                c("by", Ty::U32),
                n("src", Ty::U32),
                n("arrived", Ty::I64),
            ],
        ),
        core(
            "object",
            &[
                c("t", Ty::I64),
                c("o", Ty::U32),
                c("class", Ty::Str),
                c("simple", Ty::Bool),
                c("ring", Ty::Json),
                c("z0", Ty::F32),
                c("z1", Ty::F32),
                n("src", Ty::U32),
                n("arrived", Ty::I64),
            ],
        ),
        core(
            "objgone",
            &[
                c("t", Ty::I64),
                c("o", Ty::U32),
                c("why", Ty::Str),
                n("src", Ty::U32),
                n("arrived", Ty::I64),
            ],
        ),
        core(
            "gstate",
            &[
                c("t", Ty::I64),
                c("g", Ty::U32),
                c("beh", Ty::Str),
                c("combat", Ty::Str),
                c("speed", Ty::Str),
                c("wp", Ty::U32),
                n("src", Ty::U32),
                n("arrived", Ty::I64),
            ],
        ),
        core(
            "waypoints",
            &[
                c("t", Ty::I64),
                c("g", Ty::U32),
                c("i", Ty::U32),
                c("x", Ty::F32),
                c("y", Ty::F32),
                c("type", Ty::Str),
                c("beh", Ty::Str),
                c("speed", Ty::Str),
                c("radius", Ty::F32),
                n("src", Ty::U32),
                n("arrived", Ty::I64),
            ],
        ),
        core(
            "mark",
            &[
                c("t", Ty::I64),
                c("text", Ty::Str),
                c("fields", Ty::Json),
                n("src", Ty::U32),
                n("arrived", Ty::I64),
            ],
        ),
        core(
            "player",
            &[
                c("t", Ty::I64),
                c("uid", Ty::Str),
                c("name", Ty::Str),
                c("unit", Ty::U32),
                c("op", Ty::Str),
                n("src", Ty::U32),
                n("arrived", Ty::I64),
            ],
        ),
        core(
            "member",
            &[
                c("t", Ty::I64),
                c("unit", Ty::U32),
                c("group", Ty::U32),
                c("op", Ty::Str),
                n("src", Ty::U32),
                n("arrived", Ty::I64),
            ],
        ),
        core(
            "marker",
            &[
                c("t", Ty::I64),
                c("name", Ty::Str),
                c("op", Ty::Str),
                n("owner", Ty::U32),
                c("channel", Ty::Str),
                c("type", Ty::Str),
                c("color", Ty::Str),
                c("text", Ty::Str),
                c("shape", Ty::Str),
                c("size_x", Ty::F32),
                c("size_y", Ty::F32),
                c("dir", Ty::F32),
                c("x", Ty::F32),
                c("y", Ty::F32),
                n("alpha", Ty::F32),
                n("brush", Ty::Str),
                n("poly", Ty::ListF32),
                n("src", Ty::U32),
                n("arrived", Ty::I64),
            ],
        ),
        core(
            "server",
            &[
                c("t", Ty::I64),
                c("fps", Ty::F32),
                c("fps_min", Ty::F32),
                c("units", Ty::U32),
                c("groups", Ty::U32),
                c("rec_ms", Ty::F32),
                n("src", Ty::U32),
                n("arrived", Ty::I64),
            ],
        ),
        core(
            "env",
            &[
                c("t", Ty::I64),
                c("overcast", Ty::F32),
                c("rain", Ty::F32),
                c("fog", Ty::F32),
                c("wind_x", Ty::F32),
                c("wind_y", Ty::F32),
                c("sun_or_moon", Ty::F32),
                c("daytime", Ty::F32),
                n("src", Ty::U32),
                n("arrived", Ty::I64),
            ],
        ),
        core(
            "side",
            &[
                c("t", Ty::I64),
                c("unit", Ty::U32),
                c("side", Ty::Str),
                n("src", Ty::U32),
                n("arrived", Ty::I64),
            ],
        ),
        core(
            "respawn",
            &[
                c("t", Ty::I64),
                c("unit", Ty::U32),
                n("old_unit", Ty::U32),
                n("src", Ty::U32),
                n("arrived", Ty::I64),
            ],
        ),
        core(
            "owner",
            &[
                c("t", Ty::I64),
                c("u", Ty::U32),
                c("machine", Ty::U32),
                n("src", Ty::U32),
                n("arrived", Ty::I64),
            ],
        ),
        core(
            "client",
            &[
                c("t", Ty::I64),
                c("machine", Ty::U32),
                c("uid", Ty::Str),
                c("version", Ty::Str),
                c("op", Ty::Str),
                n("src", Ty::U32),
                n("arrived", Ty::I64),
            ],
        ),
        core(
            "end",
            &[
                c("t", Ty::I64),
                c("reason", Ty::Str),
                n("src", Ty::U32),
                n("arrived", Ty::I64),
            ],
        ),
    ]
}
