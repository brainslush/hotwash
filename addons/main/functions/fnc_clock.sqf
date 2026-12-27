#include "..\script_component.hpp"
// From a client: its own clock, sent back with the mission's time, so it can tell the difference
// (fnc_clockBack).
params [["_tick", 0, [0]], ["_says", 0, [0]]];
if (!isServer) exitWith {};
private _m = [remoteExecutedOwner, _says] call hotwash_fnc_sender;
if (_m > 2) then { [_tick, time] remoteExecCall ["hotwash_fnc_clockBack", _m] };
