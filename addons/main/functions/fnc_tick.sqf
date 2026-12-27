#include "..\script_component.hpp"
// The recorder's per-frame handler, every tick_s (fnc_start): new men and vehicles into the
// roster (and respawn rows), every man's raw state into a frame (the extension's writer applies
// the movement rule, design 6.3), the vehicles' rule, a share of the group polls, every push_s
// the player poll, the group sweep, the marker updates and a batch, and the server (10 s) and
// environment (60 s) rows.
private _t0 = diag_tickTime;
private _t = time;
private _tms = (_t * 1000) toFixed 0;
private _n = hotwash_tickN;
hotwash_tickN = _n + 1;

// Seen by EntityCreated or EntityRespawned last tick (by now in their group), or at the start.
if (hotwash_new isNotEqualTo []) then {
    private _new = hotwash_new;
    hotwash_new = [];
    { if (alive _x) then { [_x] call hotwash_fnc_unit } } forEach _new;
};
// EntityRespawned last tick: the new man is numbered by now; old_unit null when the old one was
// never recorded (or is gone).
if (hotwash_respawns isNotEqualTo []) then {
    private _rs = hotwash_respawns;
    hotwash_respawns = [];
    {
        _x params ["_rt", "_newU", "_oldU"];
        private _old = _oldU getVariable ["hotwash_u", ["", 0]];
        private _rec = ["respawn", _rt, [_newU] call hotwash_fnc_unit];
        if ((_old select 0) == hotwash_run) then { _rec pushBack (_old select 1) };
        hotwash_events pushBack _rec;
    } forEach _rs;
};

private _t1 = diag_tickTime;
// A man killed leaves the list in fnc_killed, one deleted in the EntityDeleted handler; one dead
// unseen by this filter, every hotwash_groupN-th tick (once a second at the defaults).
if (_n % hotwash_groupN == 0) then { hotwash_men = hotwash_men select { alive _x } };
// fnc_man's state, inlined (no function call, no local, no branch per man): only reads, the
// rule is in the extension. The vehicle's number is its hotwash_nv (objNull's default 0: on foot);
// every living vehicle is numbered by the roster above before a man can be read in it (a wreck,
// which the roster skips, reads 0 here; fnc_man at a death still numbers it).
if (hotwash_men isNotEqualTo []) then {
    hotwash_tracks pushBack [_tms, hotwash_men apply {
        [_x getVariable [hotwash_nv, 0], getPosATL _x, getDir _x, animationState _x, unitPos _x, damage _x,
            (objectParent _x) getVariable [hotwash_nv, 0], velocity _x]
    }];
};

private _t2 = diag_tickTime;
hotwash_vehs = hotwash_vehs select { alive _x };
{ [_x, _t, _tms] call hotwash_fnc_veh } forEach hotwash_vehs;

private _t3 = diag_tickTime;
hotwash_groups = hotwash_groups select { !isNull _x };
private _groupK = _n % hotwash_groupN;
{
    if (_forEachIndex % hotwash_groupN == _groupK) then { [_x, _tms] call hotwash_fnc_groupPoll };
} forEach hotwash_groups;

private _t4 = diag_tickTime;
// Once a second, before the push (counted in its piece): the player poll, the groups not seen
// yet (one a headless client made, an empty one a man joined), the markers' updates.
if (_t - hotwash_lastPush >= hotwash_pushS) then {
    ["poll"] call hotwash_fnc_player;
    call hotwash_fnc_owners;
    {
        if (((_x getVariable ["hotwash_g", ["", 0]]) select 0) != hotwash_run && { (units _x) findIf { _x isKindOf "Man" } >= 0 }) then {
            [_x] call hotwash_fnc_group;
        };
    } forEach allGroups;
    ["flush"] call hotwash_fnc_marker;
    call hotwash_fnc_push;
};
if (_t >= hotwash_srvNext) then { [_t, _tms] call hotwash_fnc_server };
if (_t >= hotwash_envNext) then { [_t, _tms] call hotwash_fnc_env };

private _t5 = diag_tickTime;
private _all = _t5 - _t0;
hotwash_cost set [0, (hotwash_cost select 0) + 1];
hotwash_cost set [1, (hotwash_cost select 1) + _all];
hotwash_cost set [2, (hotwash_cost select 2) max _all];
{ hotwash_cost set [_x select 0, (hotwash_cost select (_x select 0)) + (_x select 1)] }
    forEach [[6, _t1 - _t0], [7, _t2 - _t1], [8, _t3 - _t2], [9, _t4 - _t3], [10, _t5 - _t4]];
