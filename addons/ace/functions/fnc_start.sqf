#include "..\script_component.hpp"
// hotwash_started, on the server: the plugin's tables, the settings rows, then the wounds (fnc_watch).
params ["_run"];
hotwash_ace_run = "";
private _ok = ["ace", PLUGIN_VERSION, [
    ["settings", [["name", "Str"], ["value", "Json", true]]],
    ["wound", [["unit", "U32"], ["part", "Str"], ["type", "Str"], ["severity", "Str"], ["shooter", "U32", true], ["ammo", "Str", true]]],
    ["uncon", [["unit", "U32"], ["on", "Bool"]]],
    ["death", [["unit", "U32"], ["instigator", "U32", true], ["cause", "Str"]]],
    ["treat", [["unit", "U32"], ["medic", "U32", true], ["what", "Str"], ["item", "Str", true], ["part", "Str", true], ["done", "Bool"]]],
    ["body", [["unit", "U32"], ["bleeding", "F32"], ["arrest", "Bool"], ["tourniquets", "U32"], ["fractures", "U32"], ["splints", "U32"], ["open", "U32"]]],
    ["vitals", [["unit", "U32"], ["blood", "F32"], ["pulse", "F32"], ["low", "F32"], ["high", "F32"], ["pain", "F32"], ["spo2", "F32", true]]]
]] call hotwash_fnc_register;
if (!_ok) exitWith { diag_log text format ["[hotwash_ace] run %1: tables not registered, not recording ACE", _run] };
hotwash_ace_run = _run;
[] call hotwash_ace_fnc_settings;
[_run] call hotwash_ace_fnc_watch;
