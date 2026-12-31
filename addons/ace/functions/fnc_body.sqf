#include "..\script_component.hpp"
// A man's medical state, server only: [unit] call hotwash_ace_fnc_body, when something of it changed.
// An ace.body row, and what changed goes to hotwash_ace_ch, from which fnc_treat takes the part of a
// treatment: [time, what, part or item, taken]. A stitch and a tourniquet taken off are not in ACE's
// log: they are treatments of their own here.
params ["_unit"];
private _sums = {
    private _wounds = _unit getVariable [_this, 0];
    if (_wounds isEqualType 0) exitWith { [0, 0, 0, 0, 0, 0] };
    PARTS apply {
        private _sum = 0;
        { _sum = _sum + (_x select 1) } forEach (_wounds getOrDefault [_x, []]);
        _sum
    }
};
private _bits = {
    params ["_list", "_is"];
    private _n = 0;
    { if (_x call _is) then { _n = _n + 2 ^ _forEachIndex } } forEach _list;
    _n
};
private _fractures = _unit getVariable ["ace_medical_fractures", [0, 0, 0, 0, 0, 0]];
private _now = [
    "ace_medical_openWounds" call _sums,
    "ace_medical_stitchedWounds" call _sums,
    (_unit getVariable ["ace_medical_tourniquets", [0, 0, 0, 0, 0, 0]]) apply { parseNumber (_x != 0) },
    _fractures apply { parseNumber (_x == -1) }
];
private _old = _unit getVariable "hotwash_ace_st";
_unit setVariable ["hotwash_ace_st", _now];
private _changes = _unit getVariable "hotwash_ace_ch";
private _pending = _unit getVariable "hotwash_ace_pd";
{
    _x params ["_which", "_what", "_sign"];
    private _was = _old select _which;
    {
        if ((_x - (_was select _forEachIndex)) * _sign > 0.001) then {
            private _part = PARTS select _forEachIndex;
            if (_what in ["stitch", "tourniquet_off"]) then {
                _pending pushBack [time, NOW_MS, _what, 0, _part];
            } else {
                _changes pushBack [time, _what, _part, false];
            };
        };
    } forEach (_now select _which);
} forEach [[0, "bandage", -1], [1, "stitch", 1], [2, "tourniquet", 1], [2, "tourniquet_off", -1], [3, "splint", 1]];

private _bleeding = _unit getVariable ["ace_medical_woundBleeding", 0];
private _row = [
    _unit getVariable ["ace_medical_inCardiacArrest", false],
    [_now select 2, { _x > 0 }] call _bits,
    [_fractures, { _x == 1 }] call _bits,
    [_now select 3, { _x > 0 }] call _bits,
    [_now select 0, { _x > 0.001 }] call _bits
];
// The bleeding falls a little all the time: a row for 5 %, and when it begins or ends.
(_unit getVariable "hotwash_ace_bd") params ["_rowWas", "_bledWas"];
if (_row isEqualTo _rowWas
    && { (_bleeding > 0) isEqualTo (_bledWas > 0) }
    && { abs (_bleeding - _bledWas) <= 0.05 * (_bledWas max 0.000001) }) exitWith {};
_unit setVariable ["hotwash_ace_bd", [_row, _bleeding]];
["ace.body", [[_unit] call hotwash_fnc_id, _bleeding] + _row] call hotwash_fnc_record;
