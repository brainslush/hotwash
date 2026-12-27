#include "..\script_component.hpp"
// hotwash_started, on the server: the plugin's tables, the settings rows, then the wounds (fnc_watch).
params ["_run"];
hotwash_ace_run = "";
private _ok = ["ace", PLUGIN_VERSION, [
    ["settings", [["name", "Str"], ["value", "Json", true]]],
    ["wound", [["unit", "U32"], ["part", "Str"], ["type", "Str"], ["severity", "Str"], ["shooter", "U32", true], ["ammo", "Str", true]]],
    ["uncon", [["unit", "U32"], ["on", "Bool"]]],
    ["death", [["unit", "U32"], ["instigator", "U32", true], ["cause", "Str"]]]
]] call hotwash_fnc_register;
if (!_ok) exitWith { diag_log text format ["[hotwash_ace] run %1: tables not registered, not recording ACE", _run] };
hotwash_ace_run = _run;
[] call hotwash_ace_fnc_settings;
[_run] call hotwash_ace_fnc_watch;
