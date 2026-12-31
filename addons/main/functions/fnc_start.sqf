#include "..\script_component.hpp"
// ADDON_GIT, written by tools/dev/build_mod.sh: a plain `hemtt build` fails here without it.
#include "..\script_build.hpp"
// Start recording a run (design 6.1). Server only. XEH_postInit calls it when hotwash_enabled is on;
// a mission or test may call it itself:
//   [] call hotwash_fnc_start
// All arguments are optional: [_runId, _tags, _dir]. _runId defaults to
// "<mission>-<yyyymmdd>-<hhmmss>" (UTC); _tags is a hash map (or [key, value] pairs) for the run
// record; _dir defaults to the hotwash_dir setting, and when that is empty the extension takes
// HOTWASH_RUNS from its environment, else hotwash-runs in the server's folder. Nothing starts without
// the extension (its version empty).
// Recording stops with hotwash_fnc_stop or at mission end (Ended, MPEnded); a run its mission left
// open (#restart, #missions) is ended "abandoned" by the next mission's start.
// Returns the run's folder, "" when it did not start.
params [["_runId", ""], ["_tags", createHashMap], ["_dir", ""]];
if (!isServer) exitWith { "" };
if (missionNamespace getVariable ["hotwash_on", false]) exitWith { missionNamespace getVariable ["hotwash_path", ""] };
// One start at a time: the check and the claim unscheduled (a scheduled caller, e.g. a
// mission's initServer.sqf beside the CBA auto start, can be suspended anywhere else); the
// claim is dropped at every exit below and once hotwash_on is set. A second start meanwhile
// would make the extension end the first run abandoned.
private _busy = true;
isNil {
    _busy = (missionNamespace getVariable ["hotwash_on", false]) || { missionNamespace getVariable ["hotwash_starting", false] };
    if (!_busy) then { hotwash_starting = true };
};
if (_busy) exitWith {
    diag_log text "[hotwash] start skipped: a start is under way or a run records";
    missionNamespace getVariable ["hotwash_path", ""]
};
if (_runId == "") then {
    private _ok = toArray "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-_.";
    private _name = toString ((toArray missionName) apply { [95, _x] select (_x in _ok) });
    private _two = { if (_this < 10) then { "0" + str _this } else { str _this } };
    systemTimeUTC params ["_y", "_mo", "_d", "_h", "_mi", "_s"];
    _runId = format ["%1-%2%3%4-%5%6%7", _name, _y, _mo call _two, _d call _two, _h call _two, _mi call _two, _s call _two];
};
if (_tags isEqualType []) then { _tags = createHashMapFromArray _tags };
// The extension's version: "" when hotwash_x64 did not load (callExtension then answers "" with
// code 0, which would pass for a start).
private _ext = (["version"] call hotwash_fnc_extCall) select 0;
private _addon = QUOTE(VERSION_STR) + "+" + ADDON_GIT;
if (_ext == "") exitWith {
    hotwash_starting = false;
    diag_log text format ["[hotwash] run %1 did not start: no extension (hotwash_x64 not loaded; addon %2)", _runId, _addon];
    ""
};
// The builds' commits (after the "+"; "-dirty" aside) should be the same.
private _commit = { ((_this splitString "+") param [1, ""]) regexReplace ["-dirty$", ""] };
diag_log text format ["[hotwash] extension %1, addon %2%3", _ext, _addon,
    ["", " (not the same commit)"] select ((_ext call _commit) != (_addon call _commit))];
if (_dir == "") then { _dir = missionNamespace getVariable ["hotwash_dir", ""] };

// The movement rule's parameters (applied by the extension's writer to the men, here to the
// vehicles) and the part span; the run record keeps them.
private _settings = createHashMapFromArray [
    ["tick_s", 0.25],
    ["dev_m", missionNamespace getVariable ["hotwash_devM", 1]],
    ["turn_deg", missionNamespace getVariable ["hotwash_turnDeg", 20]],
    ["gap_s", missionNamespace getVariable ["hotwash_gapS", 10]],
    ["dmg_step", missionNamespace getVariable ["hotwash_dmgStep", 0.05]],
    ["part_s", missionNamespace getVariable ["hotwash_partSeconds", 60]],
    ["group_s", 1], ["push_s", 1], ["server_s", 10], ["env_s", 60], ["player_s", 1],
    ["events", ["fired", "hit", "killed", "marker", "member", "player", "respawn"]],
    ["min_players", missionNamespace getVariable ["hotwash_minPlayers", 1]],
    ["addon", _addon],
    ["ext", _ext]
];
private _t0 = NOW_MS;
private _meta = createHashMapFromArray [
    ["mission", missionName],
    ["world", worldName],
    ["t", _t0],
    ["settings", _settings],
    ["tags", _tags]
];
private _version = [] call hotwash_fnc_worldVersion;
if (_version != "") then { _meta set ["world_version", _version] };
private _ret = ["start", [_runId, _dir, _meta call CBA_fnc_encodeJSON]] call hotwash_fnc_extCall;
_ret params ["_path", "_code"];
if (_code != 0 || { _path == "" }) exitWith {
    hotwash_starting = false;
    diag_log text format ["[hotwash] run %1 did not start: %2", _runId, _path];
    ""
};

hotwash_run = _runId;
hotwash_path = _path;
hotwash_t0 = _t0;
// Plugin tables (fnc_register): name -> the extension's id; the unknown names logged once.
hotwash_tables = createHashMap;
hotwash_unknown = createHashMap;
// Tables a row with a value str cannot write back was refused for (fnc_record), logged once.
hotwash_badRow = createHashMap;
hotwash_dev2 = (_settings get "dev_m") ^ 2;
hotwash_turn = _settings get "turn_deg";
hotwash_gap = _settings get "gap_s";
hotwash_dmg = _settings get "dmg_step";
hotwash_pushS = _settings get "push_s";
// The group poll in ticks, each tick taking its share of the groups.
hotwash_groupN = round ((_settings get "group_s") / (_settings get "tick_s")) max 1;
hotwash_next = 0;
// The run's own variable for a man's or vehicle's number (fnc_unit), a plain number: the tick
// reads it with one getVariable, and a number from an earlier run of the mission is under
// another name (hotwash_n<k>), so it is never taken for this run's.
hotwash_runK = (missionNamespace getVariable ["hotwash_runK", 0]) + 1;
hotwash_nv = format ["hotwash_n%1", hotwash_runK];
hotwash_nextG = 0;
hotwash_men = [];
hotwash_vehs = [];
hotwash_groups = [];
hotwash_tracks = [];
hotwash_events = [];
hotwash_tickN = 0;
hotwash_lastPush = time;
// Shots waiting for their projectile's first HitPart or Explode (fnc_shot, fnc_shotEnd; one
// whose projectile is gone first goes out from the push without an impact): number ->
// [the shot record without its impact, projectile]. A new map per run, so a projectile of an
// earlier run finds nothing.
hotwash_shots = createHashMap;
hotwash_shotN = 0;
// Ammo class -> whether its projectile can explode (fnc_shot: an Explode handler only then).
hotwash_ammoExplodes = createHashMap;
// [ticks, tick s, longest tick s, event handler s, pushes, full, then the tick's pieces in s:
// roster, men, vehicles, group polls, push; then of the push piece the batch's own s (str and
// callExtension, fnc_push) and of that the callExtension's]
hotwash_cost = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
hotwash_objN = 0;
hotwash_simple = [];
// Objects created since the last push: a script creates, then turns and places, so the push
// reads their pose, not EntityCreated.
hotwash_objNew = [];
// Players (fnc_player): uid -> [unit, unit id, name]; connection ids PlayerDisconnected named.
hotwash_players = createHashMap;
hotwash_usersGone = [];
// Markers (fnc_marker): name -> [owner id, channel, state]; name -> time of its last update.
hotwash_markers = createHashMap;
hotwash_markerDirty = createHashMap;
// Clients that record their own men (fnc_hello): machine -> [from when s, last message s, uid, version].
hotwash_clOn = createHashMap;
// EntityRespawned's [ms, new, old] for the next tick.
hotwash_respawns = [];
// The server row every 10 s (first 10 s in), the environment row every 60 s (first at once).
hotwash_srvNext = time + 10;
hotwash_srvCost = 0;
hotwash_envNext = time;
// Unscheduled from the snapshots to the handlers: a caller in scheduled code is not suspended
// in between, so nothing is created, deleted or destroyed unseen.
// The start scan's [ms, objects numbered], for the log line.
private _scan = [];
isNil {
    // Men and vehicles the tick has not seen yet: everything now, then what EntityCreated and
    // EntityRespawned add (no scan of allUnits per tick).
    hotwash_new = allUnits + (vehicles select { !(_x isKindOf "Man") });
    // Mission objects: numbered from 1 (hotwash_o on each), the simple ones also kept as
    // [object, number] for the push's deletion check.
    private _t0 = diag_tickTime;
    { [_x] call hotwash_fnc_obj } forEach allMissionObjects "";
    _scan = [(diag_tickTime - _t0) * 1000, hotwash_objN];
    ["scan"] call hotwash_fnc_marker;
    hotwash_on = true;
    hotwash_starting = false;
    // [event, handler id] pairs, removed by fnc_stop.
    hotwash_meh = [
        addMissionEventHandler ["EntityKilled", { _this call hotwash_fnc_killed }],
        addMissionEventHandler ["EntityCreated", {
            params ["_e"];
            if (_e isKindOf "AllVehicles") then { hotwash_new pushBack _e } else { hotwash_objNew pushBack _e };
        }],
        addMissionEventHandler ["EntityDeleted", {
            params ["_e"];
            private _t0 = diag_tickTime;
            private _rec = _e getVariable ["hotwash_o", ["", 0]];
            if ((_rec select 0) == hotwash_run) then {
                hotwash_events pushBack ["objgone", NOW_MS, _rec select 1, "deleted"];
            };
            // A man deleted alive leaves the tick's list now (fnc_tick filters only once a second).
            if (_e isKindOf "Man") then {
                private _k = hotwash_men find _e;
                if (_k >= 0) then { hotwash_men deleteAt _k };
            };
            hotwash_cost set [3, (hotwash_cost select 3) + diag_tickTime - _t0];
        }],
        addMissionEventHandler ["EntityRespawned", {
            params ["_new", "_old"];
            // The engine gives the new man every variable of the old one, on this machine too: without
            // these he is a man not seen yet, and gets a number of his own (fnc_unit).
            { _new setVariable [_x, nil] } forEach ["hotwash_u", hotwash_nv, "hotwash_last", "hotwash_ug", "hotwash_us", "hotwash_own", "hotwash_eh"];
            hotwash_new pushBack _new;
            hotwash_respawns pushBack [NOW_MS, _new, _old];
        }],
        addMissionEventHandler ["Ended", { ["mission end"] call hotwash_fnc_stop }],
        addMissionEventHandler ["MPEnded", { ["mission end"] call hotwash_fnc_stop }],
        // The handlers' _local is "changed on this machine", true for the server's own global
        // markers too (capture probe raw lines): not a filter.
        addMissionEventHandler ["MarkerCreated", {
            params ["_m", "_channel", "_owner"];
            ["create", _m, _channel, _owner] call hotwash_fnc_marker;
        }],
        addMissionEventHandler ["MarkerUpdated", { ["update", _this select 0] call hotwash_fnc_marker }],
        addMissionEventHandler ["MarkerDeleted", { ["delete", _this select 0] call hotwash_fnc_marker }],
        addMissionEventHandler ["PlayerDisconnected", {
            params ["", "_uid", "", "", "_owner", "_idstr"];
            ["gone", _uid, _idstr] call hotwash_fnc_player;
            [_owner, false] call hotwash_fnc_clientOff;
        }]
    ];
    private _ids = hotwash_meh;
    hotwash_meh = [];
    {
        hotwash_meh pushBack [_x, _ids select _forEachIndex];
    } forEach ["EntityKilled", "EntityCreated", "EntityDeleted", "EntityRespawned", "Ended", "MPEnded",
        "MarkerCreated", "MarkerUpdated", "MarkerDeleted", "PlayerDisconnected"];
    hotwash_pfh = [hotwash_fnc_tick, _settings get "tick_s"] call CBA_fnc_addPerFrameHandler;
};
diag_log text format ["[hotwash] recording %1 to %2; start scan %3 objects in %4 ms", _runId, _path,
    _scan select 1, (_scan select 0) toFixed 1];
// Plugins register here (hotwash_fnc_register), before the first push (docs/plugins.md).
["hotwash_started", [_runId]] call CBA_fnc_localEvent;
// Clients with the mod, those here and those to come, announce themselves (fnc_clientLive).
hotwash_live = [_runId, PROTOCOL];
publicVariable "hotwash_live";
_path
