#include "..\script_component.hpp"
// The recorder's number for a group, 0 for none; seen first, its group record is queued and it
// gets the group handlers UnitJoined, UnitLeft and LeaderChanged (fnc_member). A group first seen
// after men of this run are already in it (made and joined in one frame, before the tick's
// sweep found it) gets a join row for each of them now.
params ["_g"];
if (isNull _g) exitWith { 0 };
private _rec = _g getVariable ["hotwash_g", ["", 0]];
if ((_rec select 0) == hotwash_run) exitWith { _rec select 1 };
hotwash_nextG = hotwash_nextG + 1;
private _id = hotwash_nextG;
_g setVariable ["hotwash_g", [hotwash_run, _id]];
{ _g setVariable [_x, nil] } forEach ["hotwash_gs", "hotwash_wp", "hotwash_gsides"];
hotwash_groups pushBack _g;
private _tms = NOW_MS;
hotwash_events pushBack ["group", _tms, _id, str _g, str side _g, groupId _g];
private _old = _g getVariable ["hotwash_geh", []];
{ _g removeEventHandler [_x, _old select _forEachIndex] } forEach (["UnitJoined", "UnitLeft", "LeaderChanged"] select [0, count _old]);
_g setVariable ["hotwash_geh", [
    _g addEventHandler ["UnitJoined", { ["join", _this select 0, _this select 1] call hotwash_fnc_member }],
    _g addEventHandler ["UnitLeft", { ["leave", _this select 0, _this select 1] call hotwash_fnc_member }],
    _g addEventHandler ["LeaderChanged", { ["leader", _this select 0, _this select 1] call hotwash_fnc_member }]
]];
{
    if (((_x getVariable ["hotwash_u", ["", 0]]) select 0) == hotwash_run && { (_x getVariable ["hotwash_ug", 0]) != _id }) then {
        _x setVariable ["hotwash_ug", _id];
        hotwash_events pushBack ["member", _tms, (_x getVariable "hotwash_u") select 1, _id, "join"];
    };
} forEach units _g;
_id
