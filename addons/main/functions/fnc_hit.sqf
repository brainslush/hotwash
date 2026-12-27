#include "..\script_component.hpp"
// Hit on a recorded man: the hit's damage and his damage after it; by is the instigator (else
// the source), 0 unknown. Not when his owner records it (Hit fires only where the man is local, so
// the server sees it for its own men and in the moment of a change of owner).
params ["_unit", "_source", "_damage", ["_instigator", objNull]];
if !(missionNamespace getVariable ["hotwash_on", false]) exitWith {};
if (CLIENT_HAS(_unit)) exitWith {};
private _t0 = diag_tickTime;
private _by = [_instigator, _source] select (isNull _instigator);
hotwash_events pushBack ["hit", NOW_MS, [_unit] call hotwash_fnc_unit, [_by] call hotwash_fnc_unit, _damage, damage _unit];
hotwash_cost set [3, (hotwash_cost select 3) + diag_tickTime - _t0];
