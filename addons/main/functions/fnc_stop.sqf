#include "..\script_component.hpp"
// Stop the run: the CBA event hotwash_stopping ([run_id]; plugins record their last rows, native
// plugins finish their writers, docs/plugins.md), shots still in flight written without their
// impact, the last batch, then the extension's stop (the parts merged, an attached plugin's too).
// [] call hotwash_fnc_stop; _reason "stop" or "mission end".
// Returns the run's folder, "" when nothing was recording.
params [["_reason", "stop"]];
if !(missionNamespace getVariable ["hotwash_on", false]) exitWith { "" };
// Clients stop and drop what they have not sent (fnc_clientLive); nothing waits for them.
hotwash_live = [];
publicVariable "hotwash_live";
[hotwash_pfh] call CBA_fnc_removePerFrameHandler;
["hotwash_stopping", [hotwash_run]] call CBA_fnc_localEvent;
// Counted as a tick's push piece (fnc_tick) and in the ticks' time, not as a tick.
private _t0 = diag_tickTime;
{ hotwash_events pushBack (_y select 0) } forEach hotwash_shots;
hotwash_shots = createHashMap;
["flush", "all"] call hotwash_fnc_marker;
call hotwash_fnc_push;
private _push = diag_tickTime - _t0;
hotwash_cost set [1, (hotwash_cost select 1) + _push];
hotwash_cost set [10, (hotwash_cost select 10) + _push];
hotwash_on = false;
{ removeMissionEventHandler _x } forEach hotwash_meh;
{
    private _g = _x;
    private _eh = _g getVariable ["hotwash_geh", []];
    if (count _eh == 3) then {
        { _g removeEventHandler [_x, _eh select _forEachIndex] } forEach ["UnitJoined", "UnitLeft", "LeaderChanged"];
    };
    _g setVariable ["hotwash_geh", nil];
} forEach (hotwash_groups select { !isNull _x });
{
    private _eh = _x getVariable ["hotwash_eh", []];
    if (_eh isNotEqualTo []) then {
        _x removeEventHandler ["FiredMan", _eh select 0];
        _x removeEventHandler ["Hit", _eh select 1];
        _x setVariable ["hotwash_eh", nil];
    };
} forEach hotwash_men + allDeadMen;
private _out = (["stop", [_reason]] call hotwash_fnc_extCall) param [0, ""];
hotwash_cost params ["_ticks", "_s", "_max", "_eh", "_pushes", "_full"];
diag_log text format ["[hotwash] stopped %1 (%2): %3 ticks, %4 ms in ticks (longest %5 ms), %6 ms in event handlers, %7 pushes, %8 refused; %9",
    hotwash_run, _reason, _ticks, round (_s * 1000), round (_max * 10000) / 10, round (_eh * 1000), _pushes, _full, _out];
_out
