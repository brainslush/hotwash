#include "..\script_component.hpp"
// EntityKilled: for a recorded mission object the objgone record (it stays, a ruin or a wreck);
// for a recorded man or vehicle, its last sample, then the kill record. A plugin may name the
// killer and instigator instead of the engine: hotwash_fnc_killerHook, code [unit, killer,
// instigator] -> [killer, instigator] (addons/ace sets it when ACE medical is loaded).
params ["_unit", "_killer", "_instigator"];
private _t0 = diag_tickTime;
private _obj = _unit getVariable ["hotwash_o", ["", 0]];
if ((_obj select 0) == hotwash_run) exitWith {
    hotwash_events pushBack ["objgone", NOW_MS, _obj select 1, "destroyed"];
    hotwash_cost set [3, (hotwash_cost select 3) + diag_tickTime - _t0];
};
private _rec = _unit getVariable ["hotwash_u", ["", 0]];
if ((_rec select 0) != hotwash_run) exitWith {};
private _tms = NOW_MS;
if (!isNil "hotwash_fnc_killerHook") then {
    private _by = [_unit, _killer, _instigator] call hotwash_fnc_killerHook;
    _killer = _by select 0;
    _instigator = _by select 1;
};
if (_unit isKindOf "Man") then {
    // Out of the tick's list now (its filter runs once a second, fnc_tick).
    private _k = hotwash_men find _unit;
    if (_k >= 0) then { hotwash_men deleteAt _k };
    // Given to another machine since the last look: its rows on his last hits need that.
    [_unit, _tms] call hotwash_fnc_owner;
    // A frame of its own, every state in it a sample.
    hotwash_tracks pushBack [_tms, [[_unit] call hotwash_fnc_man], true];
} else {
    [_unit, time, _tms, true] call hotwash_fnc_veh;
};
hotwash_events pushBack ["kill", _tms, _rec select 1, [_killer] call hotwash_fnc_unit, [_instigator] call hotwash_fnc_unit];
hotwash_cost set [3, (hotwash_cost select 3) + diag_tickTime - _t0];
