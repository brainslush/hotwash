#include "..\script_component.hpp"
// hotwash_started: the plugin's tables, the settings rows, the wounds as they are now (a man's wounds
// from before the run are not recorded), the wound poll.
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
// Men whose wounds the poll compares (fnc_wound adds the ones it sees first).
hotwash_ace_watch = [];
{
    private _w = _x getVariable "ace_medical_openWounds";
    if (!isNil "_w") then {
        _x setVariable ["hotwash_ace_r", _run];
        _x setVariable ["hotwash_ace_w", +_w];
        _x setVariable ["hotwash_ace_b", +(_x getVariable ["ace_medical_bandagedWounds", 0])];
        _x setVariable ["hotwash_ace_c", createHashMap];
        hotwash_ace_watch pushBack _x;
    };
} forEach allUnits;
// The poll's cost: [polls, s, longest s].
hotwash_ace_cost = [0, 0, 0];
hotwash_ace_pfh = [{ [] call hotwash_ace_fnc_poll }, 0.5] call CBA_fnc_addPerFrameHandler;
