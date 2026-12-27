#include "..\script_component.hpp"
// A core.owner row when a man's owner is another than last seen: [man, ms] call hotwash_fnc_owner, once
// a second (fnc_owners) and at his death (fnc_killed), after which nobody asks.
params ["_man", "_tms"];
private _own = owner _man;
if (_own == (_man getVariable ["hotwash_own", -1])) exitWith {};
_man setVariable ["hotwash_own", _own];
hotwash_events pushBack ["owner", _tms, _man getVariable [hotwash_nv, 0], _own];
