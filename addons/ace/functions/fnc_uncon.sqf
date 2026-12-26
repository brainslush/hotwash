#include "..\script_component.hpp"
// ace_unconscious (global: the server sees it for every unit): an ace.uncon row, on or off.
params ["_unit", "_state"];
if (hotwash_ace_run == "") exitWith {};
["ace.uncon", [[_unit] call hotwash_fnc_id, _state]] call hotwash_fnc_record;
