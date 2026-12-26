#include "..\script_component.hpp"
// A plugin's tables for this run (design 5.1, docs/plugins.md), server only, in the CBA event
// hotwash_started:
//   [plugin, version, kinds] call hotwash_fnc_register
// plugin: lowercase [a-z0-9_], not "core"; version: "<major>.<minor>" (a string, digits); kinds:
// [[kind, [[column, type, nullable], ...]], ...], each kind the table <plugin>.<kind>, the types
// those of docs/format.md (I64, U32, F32, F64, Bool, Str, ListF32, ListU32, Json). The core adds
// t first (I64, ms of mission time) and src, arrived last (nullable, null for SQF rows): a kind's
// columns name none of them; nullable is true or false, false when left out. Refused (false, an
// "[hotwash] register <plugin>: ..." line, no script error) for a bad plugin name, version or kinds,
// when not recording and after the run's first push. Returns true when every kind is
// registered; a kind refused is logged and the others still register.
params [["_plugin", ""], ["_version", ""], ["_kinds", []]];
// A name: lowercase [a-z0-9_], not empty (docs/format.md, TableDef::validate_name).
private _chars = toArray "abcdefghijklmnopqrstuvwxyz0123456789_";
private _nameOk = { _this isEqualType "" && { _this != "" } && { ((toArray _this) findIf { !(_x in _chars) }) < 0 } };
private _refuse = {
    diag_log text format ["[hotwash] register %1: %2", _plugin, _this];
    false
};
if !(_plugin call _nameOk) exitWith { format ["plugin name %1 is not lowercase [a-z0-9_]", str _plugin] call _refuse };
if (_plugin == "core") exitWith { "core is the recorder's" call _refuse };
private _digits = toArray "0123456789";
private _vparts = if (_version isEqualType "") then { _version splitString "." } else { [] };
if !(count _vparts == 2 && { (_vparts joinString ".") == _version }
    && { (_vparts findIf { ((toArray _x) findIf { !(_x in _digits) }) >= 0 }) < 0 }) exitWith {
    format ["version %1 is not a string <major>.<minor>", str _version] call _refuse
};
if !(_kinds isEqualType [] && { _kinds isNotEqualTo [] }) exitWith { "no kinds" call _refuse };
if !(missionNamespace getVariable ["hotwash_on", false]) exitWith { "not recording" call _refuse };
if ((hotwash_cost select 4) > 0) exitWith { "refused after the first push" call _refuse };
private _all = true;
{
    private _k = _x;
    private _kind = if (_k isEqualType [] && { count _k == 2 }) then { _k select 0 } else { "" };
    private _cols = if (_kind isEqualType "" && { _kind != "" }) then { _k select 1 } else { 0 };
    private _name = format ["%1.%2", _plugin, _kind];
    // each column [name, type] or [name, type, nullable]: strings, a boolean, not the core's
    private _bad = !(_kind call _nameOk) || { !(_cols isEqualType []) } || { _cols isEqualTo [] } || {
        (_cols findIf {
            !(_x isEqualType [] && { count _x in [2, 3] } && { (_x select 0) isEqualType "" } && { (_x select 0) != "" }
                && { (_x select 1) isEqualType "" } && { count _x == 2 || { (_x select 2) isEqualType true } }
                && { !((_x select 0) in ["t", "src", "arrived"]) })
        }) >= 0
    };
    if (_bad) then {
        _all = false;
        diag_log text format ["[hotwash] register %1: kind %2 refused (a lowercase [a-z0-9_] kind and columns [[name, type, nullable], ...], nullable true or false or left out; t, src and arrived are the core's)", _name, _k];
    } else {
        private _columns = [createHashMapFromArray [["name", "t"], ["type", "I64"], ["nullable", false]]];
        {
            _x params ["_c", "_ty", ["_null", false]];
            _columns pushBack createHashMapFromArray [["name", _c], ["type", _ty], ["nullable", _null]];
        } forEach _cols;
        _columns pushBack createHashMapFromArray [["name", "src"], ["type", "U32"], ["nullable", true]];
        _columns pushBack createHashMapFromArray [["name", "arrived"], ["type", "I64"], ["nullable", true]];
        private _def = createHashMapFromArray [
            ["name", _name], ["plugin", _plugin], ["version", _version], ["columns", _columns]
        ];
        (["register", [_def call CBA_fnc_encodeJSON]] call hotwash_fnc_extCall) params ["_id", "_code"];
        if (_code == 0) then {
            hotwash_tables set [_name, parseNumber _id];
        } else {
            _all = false;
        };
    };
} forEach _kinds;
_all
