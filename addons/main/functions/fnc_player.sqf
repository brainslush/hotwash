#include "..\script_component.hpp"
// Players (core.player, design 6.2): a take row when a player is in a unit he was not in at the
// last poll, a leave row when he is no longer in it (disconnect, respawn, team switch, a slot
// change). Keyed by the Steam ID, so one who leaves and comes back (a new connection, the same
// or a new unit) gives a second take / leave pair. No leave at the stop.
//   ["poll"] call hotwash_fnc_player               the poll, once a second (fnc_tick, before a push)
//   ["gone", uid, id] call hotwash_fnc_player      PlayerDisconnected: the leave at once, and the
//                                              connection id kept out of the poll while
//                                              allUsers still lists it
// PlayerConnected carries no unit (the player is in the lobby then), so takes come from the
// poll: allUsers / getUserInfo, the unit being getUserInfo's player object (null in the lobby).
// Headless clients are not players: not recorded (the capture probe saw PlayerConnected and
// PlayerDisconnected fire for them on the server, uid "HC<n>"). Test only (rec_check, no
// person at hand): with hotwash_playerTestHC set to a unit, a headless client counts as a player in
// that unit.
// hotwash_players: uid -> [unit, unit id, name]; hotwash_usersGone: connection ids already left.
params [["_op", "poll"], ["_uid", ""], ["_id", ""]];
private _t0 = diag_tickTime;
private _leave = {
    params ["_tms", "_uid", "_had"];
    _had params ["", "_n", "_name"];
    hotwash_events pushBack ["player", _tms, _uid, _name, _n, "leave"];
};
if (_op == "gone") exitWith {
    hotwash_usersGone pushBackUnique _id;
    private _had = hotwash_players deleteAt _uid;
    if (!isNil "_had") then { [NOW_MS, _uid, _had] call _leave };
    hotwash_cost set [3, (hotwash_cost select 3) + diag_tickTime - _t0];
};

private _tms = NOW_MS;
private _ids = allUsers;
hotwash_usersGone = hotwash_usersGone arrayIntersect _ids;
private _test = missionNamespace getVariable ["hotwash_playerTestHC", objNull];
if !(_test isEqualType objNull) then { _test = objNull };
private _now = createHashMap;
{
    if !(_x in hotwash_usersGone) then {
        (getUserInfo _x) params ["", "", ["_uid", ""], ["_name", ""], "", "", "", ["_hc", false], "", "", ["_unit", objNull]];
        if (_hc) then { _unit = _test };
        if (!isNull _unit && { _uid != "" }) then { _now set [_uid, [_unit, _name]] };
    };
} forEach _ids;
// Leaves before takes, so a respawn or a switch reads leave old, take new.
{
    private _had = hotwash_players get _x;
    private _cur = _now get _x;
    if (isNil "_cur" || { (_cur select 0) isNotEqualTo (_had select 0) }) then {
        [_tms, _x, _had] call _leave;
        hotwash_players deleteAt _x;
    };
} forEach keys hotwash_players;
{
    if !(_x in hotwash_players) then {
        _y params ["_unit", "_name"];
        private _n = [_unit] call hotwash_fnc_unit;
        // Not a man or vehicle (no number): no take, tried again next poll.
        if (_n != 0) then {
            hotwash_players set [_x, [_unit, _n, _name]];
            hotwash_events pushBack ["player", _tms, _x, _name, _n, "take"];
        };
    };
} forEach _now;
