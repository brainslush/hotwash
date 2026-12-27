#include "..\script_component.hpp"
// FiredMan on a recorded man: his shot's record (fnc_shot), unless his owner records it.
params ["_unit"];
if !(missionNamespace getVariable ["hotwash_on", false]) exitWith {};
if (CLIENT_HAS(_unit)) exitWith {};
private _t0 = diag_tickTime;
private _u = _unit getVariable [hotwash_nv, 0];
if (_u == 0) then { _u = [_unit] call hotwash_fnc_unit };
[NOW_MS, _u, _this] call hotwash_fnc_shot;
hotwash_cost set [3, (hotwash_cost select 3) + diag_tickTime - _t0];
