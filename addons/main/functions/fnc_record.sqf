#include "..\script_component.hpp"
// A plugin row (design 5.1, docs/plugins.md), server only:
//   [table, row] call hotwash_fnc_record
// table: "<plugin>.<kind>" as registered; row: its columns in order, without t (the core adds
// now, ms of mission time), trailing nullable columns may be left out; src and arrived stay null.
// It goes with the next push. A table not registered in this run: the row is dropped, the first
// time per name with the line "[hotwash] unknown table <name>". A row with a value that is not a
// number, string, boolean, nil or an array of these (an object, group, side, code: str writes
// them as text the extension cannot read) is refused, the first time per table with a line.
// Returns true when queued.
params [["_table", "", [""]], ["_row", [], [[]]]];
if !(missionNamespace getVariable ["hotwash_on", false]) exitWith { false };
private _id = hotwash_tables getOrDefault [_table, 0];
if (_id == 0) exitWith {
    if !(_table in hotwash_unknown) then {
        hotwash_unknown set [_table, true];
        diag_log text format ["[hotwash] unknown table %1", _table];
    };
    false
};
// Every value plain, arrays checked inside (recursion through the caller's _plain).
private _plain = {
    (_this findIf { !(isNil "_x") && { !(_x isEqualTypeAny [0, "", true]) } && { !(_x isEqualType [] && { _x call _plain }) } }) < 0
};
if !(_row call _plain) exitWith {
    if !(_table in hotwash_badRow) then {
        hotwash_badRow set [_table, true];
        diag_log text format ["[hotwash] %1: a row with a value that is not a number, string, boolean, nil or array (an object, group, side or code? hotwash_fnc_id gives an id), refused: %2", _table, _row];
    };
    false
};
hotwash_events pushBack [_id, [NOW_MS] + _row];
true
