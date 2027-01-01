#include "..\script_component.hpp"
// The recorder's number for a man or vehicle (one numbering, so a killer can be either), 0 for
// none. Seen first: its unit or veh record is queued (a man's group record before it), and a
// man gets the FiredMan and Hit handlers.
// Numbered already is the common case (every shot's shooter, every hit, a crew): the variable is
// read before the class test (only men and vehicles carry it).
params ["_o"];
if (isNull _o) exitWith { 0 };
private _rec = _o getVariable ["hotwash_u", ["", 0]];
if ((_rec select 0) == hotwash_run) exitWith { _rec select 1 };
if !(_o isKindOf "AllVehicles") exitWith { 0 };
// A man's group numbered before he is: fnc_group's catch-up joins are for men of this run already
// in a group it sees first, not for the man being numbered now.
private _man = _o isKindOf "Man";
private _gid = if (_man) then { [group _o] call hotwash_fnc_group } else { 0 };
hotwash_next = hotwash_next + 1;
private _id = hotwash_next;
_o setVariable ["hotwash_u", [hotwash_run, _id]];
_o setVariable [hotwash_nv, _id];
_o setVariable ["hotwash_last", nil];
private _tms = NOW_MS;
// Clients name him by his netId.
hotwash_events pushBack ["net", _id, netId _o];
if (_man) then {
    private _g = group _o;
    private _role = if (leader _g == _o) then { "leader" } else { getText (configOf _o >> "role") };
    hotwash_events pushBack ["unit", _tms, _id, _gid, str side _g, typeOf _o, _role, name _o, isPlayer _o];
    // The group and side his rows put him in last (core.member, core.side; fnc_member, fnc_groupPoll).
    _o setVariable ["hotwash_ug", _gid];
    _o setVariable ["hotwash_us", side _g];
    // Who owns him (core.owner; later changes: fnc_owners).
    private _own = owner _o;
    _o setVariable ["hotwash_own", _own];
    hotwash_events pushBack ["owner", _tms, _id, _own];
    // His group's side check (fnc_groupPoll) runs in full at its next poll.
    _g setVariable ["hotwash_gsides", nil];
    if (alive _o) then {
        hotwash_men pushBack _o;
        // A man who respawned may still have the old one's handlers: only his own count.
        _o setVariable ["hotwash_eh", [
            _o addEventHandler ["FiredMan", {
                if (_thisEventHandler == (((_this select 0) getVariable ["hotwash_eh", [-1, -1]]) select 0)) then { _this call hotwash_fnc_fired };
            }],
            _o addEventHandler ["Hit", {
                if (_thisEventHandler == (((_this select 0) getVariable ["hotwash_eh", [-1, -1]]) select 1)) then { _this call hotwash_fnc_hit };
            }]
        ]];
    };
} else {
    // To the game a vehicle without living men is civilian, whoever uses it: nobody's side is known.
    private _side = if ((crew _o) findIf { alive _x } < 0) then { "UNKNOWN" } else { str side _o };
    hotwash_events pushBack ["veh", _tms, _id, typeOf _o, _side];
    if (alive _o) then { hotwash_vehs pushBack _o };
};
_id
