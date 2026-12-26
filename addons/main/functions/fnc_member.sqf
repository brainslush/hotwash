#include "..\script_component.hpp"
// Group changes (core.member, design 6.2) from the group handlers UnitJoined, UnitLeft and
// LeaderChanged that fnc_group adds to every recorded group; added on the server they fire for
// groups of headless clients too, and for groups a headless client made (capture probe).
//   [op, group, unit] call hotwash_fnc_member, op "join", "leave" or "leader"
// Only men and groups numbered in this run: one not seen yet gets its group in its core.unit row
// (a man made into a group fires UnitJoined before the tick records him). hotwash_ug on a man is the
// group his rows put him in last (fnc_unit sets it, 0 after a leave), so a join that fnc_group's
// catch-up wrote already is not written again.
params ["_op", "_g", "_u"];
if !(missionNamespace getVariable ["hotwash_on", false]) exitWith {};
private _t0 = diag_tickTime;
private _gr = _g getVariable ["hotwash_g", ["", 0]];
private _ur = _u getVariable ["hotwash_u", ["", 0]];
if ((_gr select 0) == hotwash_run && { (_ur select 0) == hotwash_run }) then {
    private _gid = _gr select 1;
    private _uid = _ur select 1;
    switch (_op) do {
        case "join": {
            if ((_u getVariable ["hotwash_ug", 0]) != _gid) then {
                _u setVariable ["hotwash_ug", _gid];
                hotwash_events pushBack ["member", NOW_MS, _uid, _gid, "join"];
            };
        };
        case "leave": {
            if ((_u getVariable ["hotwash_ug", 0]) == _gid) then { _u setVariable ["hotwash_ug", 0] };
            hotwash_events pushBack ["member", NOW_MS, _uid, _gid, "leave"];
        };
        case "leader": { hotwash_events pushBack ["member", NOW_MS, _uid, _gid, "leader"] };
    };
};
hotwash_cost set [3, (hotwash_cost select 3) + diag_tickTime - _t0];
