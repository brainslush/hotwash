#include "..\script_component.hpp"
// A mark in the run (a test's phase, a manual marker): ["text", fields] call hotwash_fnc_mark,
// fields a hash map or [key, value] pairs (not t or text). Nothing when not recording.
params ["_text", ["_fields", []]];
if !(missionNamespace getVariable ["hotwash_on", false]) exitWith {};
if (_fields isEqualType createHashMap) then { _fields = _fields apply { [_x, _y] } };
hotwash_events pushBack ["mark", NOW_MS, _text, _fields];
