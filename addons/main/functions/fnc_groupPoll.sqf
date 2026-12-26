#include "..\script_component.hpp"
// The group poll for one group: its state (gstate) and waypoints (wps), each when it changed, and
// a side row for each of its men whose side is no longer the one his rows gave (setCaptive:
// civ; a renegade: unknown; core.unit's side is his group's when first seen). A group without a
// living man is skipped. The side check runs in full only when the men or their sides differ
// from the last poll's (hotwash_gsides; fnc_unit clears it when it numbers a man of the group).
// Only for groups of hotwash_groups (numbered in this run).
params ["_g", "_tms"];
private _units = units _g;
if ((_units findIf { alive _x }) < 0) exitWith {};
private _id = (_g getVariable "hotwash_g") select 1;
private _st = [behaviour leader _g, combatMode _g, speedMode _g, currentWaypoint _g];
if (_st isNotEqualTo (_g getVariable ["hotwash_gs", []])) then {
    _g setVariable ["hotwash_gs", _st];
    hotwash_events pushBack (["gstate", _tms, _id] + _st);
};
private _wps = (waypoints _g) apply {
    private _p = waypointPosition _x;
    [_p select 0, _p select 1, waypointType _x, waypointBehaviour _x, waypointSpeed _x, waypointCompletionRadius _x]
};
if (_wps isNotEqualTo (_g getVariable ["hotwash_wp", -1])) then {
    _g setVariable ["hotwash_wp", _wps];
    hotwash_events pushBack ["wps", _tms, _id, _wps];
};
private _sides = [_units, _units apply { side _x }];
if (_sides isEqualTo (_g getVariable ["hotwash_gsides", []])) exitWith {};
{
    if (alive _x) then {
        private _r = _x getVariable ["hotwash_u", ["", 0]];
        private _s = side _x;
        if ((_r select 0) == hotwash_run && { _s isNotEqualTo (_x getVariable ["hotwash_us", _s]) }) then {
            _x setVariable ["hotwash_us", _s];
            hotwash_events pushBack ["side", _tms, _r select 1, str _s];
        };
    };
} forEach _units;
_g setVariable ["hotwash_gsides", _sides];
