#include "..\script_component.hpp"
// ace_killed (global), [unit, cause, killer, instigator]: raised on the unit's machine by ACE's
// Killed handler (ace_medical_status_fnc_handleKilled), whose killer and instigator are the
// owner's ace_medical_lastDamageSource / lastInstigator unless the cause is #scripted (then the
// engine's). An ace.death row: the instigator for the server's own man read here from
// lastInstigator (the same value), for a remote man the event's (lastInstigator is not shared;
// the capture probe found the event's and EntityKilled's instigator the same). Null when nobody.
// His last wounds first (fnc_wound), so they come before the death; none 0.25 s after it.
// On a client that records: the wounds only, the row is the server's.
params ["_unit", "_cause", "_killer", "_instigator"];
if (hotwash_ace_run == "") exitWith {};
[_unit] call hotwash_ace_fnc_wound;
_unit setVariable ["hotwash_ace_dead", [hotwash_ace_run, time]];
if (!isServer) exitWith {};
if (local _unit && { _cause != "#scripted" }) then {
    _instigator = _unit getVariable ["ace_medical_lastInstigator", _instigator];
};
private _row = [[_unit] call hotwash_fnc_id, nil, _cause];
if (!isNull _instigator) then { _row set [1, [_instigator] call hotwash_fnc_id] };
["ace.death", _row] call hotwash_fnc_record;
