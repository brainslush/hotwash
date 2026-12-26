#include "..\script_component.hpp"
// The run's number for a man, vehicle, group or mission object (design 5.1), the one the core
// tables use, so a plugin's rows join them:
//   [object_or_group] call hotwash_fnc_id
// A man or vehicle: core.unit u / core.vehicle veh (one counter); a group: core.group g; a
// simple object, Static or Thing: core.object's number. Seen first, its core record is queued as
// the core does (hotwash_fnc_unit, hotwash_fnc_group, hotwash_fnc_obj). 0 when not recording, for null and
// for anything the core does not number.
params [["_o", objNull, [objNull, grpNull]]];
if !(missionNamespace getVariable ["hotwash_on", false]) exitWith { 0 };
if (_o isEqualType grpNull) exitWith { [_o] call hotwash_fnc_group };
if (isNull _o) exitWith { 0 };
if (_o isKindOf "AllVehicles") exitWith { [_o] call hotwash_fnc_unit };
[_o] call hotwash_fnc_obj;
private _rec = _o getVariable ["hotwash_o", ["", 0]];
[0, _rec select 1] select ((_rec select 0) == hotwash_run)
