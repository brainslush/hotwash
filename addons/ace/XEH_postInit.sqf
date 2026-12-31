#include "script_component.hpp"
// ACE medical as a plugin of the core (design 6.5, docs/plugins.md "ace"), on the server and, for
// its own men's wounds and its medics' treatments, on a client with the mod. What the server gets without that (docs/results/2026-11-26-capture-probe.md):
// ace_unconscious and ace_killed are global CBA events; ace_medical_woundReceived is local, so it
// gives the shooter and ammo of a wound only for the server's own units; every unit's wounds
// (ace_medical_openWounds) are shared at once, so the wounds themselves come from that variable.
PREP(hit);
PREP(wound);
PREP(poll);
PREP(death);
PREP(watch);
PREP(kinds);
PREP(respawn);
[] call hotwash_ace_fnc_kinds;
hotwash_ace_run = "";
["ace_medical_woundReceived", { _this call hotwash_ace_fnc_hit }] call CBA_fnc_addEventHandler;
["ace_killed", { _this call hotwash_ace_fnc_death }] call CBA_fnc_addEventHandler;
addMissionEventHandler ["EntityRespawned", { _this call hotwash_ace_fnc_respawn }];
if (!isServer) exitWith {
    PREP(told);
    ["ace_treatmentStarted", { [_this, "start"] call hotwash_ace_fnc_told }] call CBA_fnc_addEventHandler;
    ["ace_treatmentSucceded", { [_this, "done"] call hotwash_ace_fnc_told }] call CBA_fnc_addEventHandler;
    ["ace_treatmentFailed", { [_this, "failed"] call hotwash_ace_fnc_told }] call CBA_fnc_addEventHandler;
    // With the core's client part (addons/main/functions/fnc_clientState.sqf, fnc_clientDrop.sqf).
    ["hotwash_client_on", { _this call hotwash_ace_fnc_watch }] call CBA_fnc_addEventHandler;
    ["hotwash_client_off", {
        if (hotwash_ace_run == "") exitWith {};
        [hotwash_ace_pfh] call CBA_fnc_removePerFrameHandler;
        hotwash_ace_run = "";
    }] call CBA_fnc_addEventHandler;
};
PREP(system);
PREP(start);
PREP(settings);
PREP(uncon);
PREP(killer);
PREP(logNew);
PREP(careOn);
PREP(care);
PREP(treat);
PREP(body);
PREP(vitals);
// fnc_wound skips a man whose wounds did not change by isEqualTo on hash maps (by content).
diag_log text format ["[hotwash_ace] hash maps compare by content: %1",
    (createHashMapFromArray [["body", [[20, 1, 0.1, 0.3]]]]) isEqualTo (createHashMapFromArray [["body", [[20, 1, 0.1, 0.3]]]])];
hotwash_ace_system = [] call hotwash_ace_fnc_system;
if !(isClass (configFile >> "ace_medical_treatment_actions")) then {
    diag_log text "[hotwash_ace] no ace_medical_treatment: no treatments are recorded";
};
// The core's kill takes its killer and instigator through this hook (addons/main/functions/fnc_killed.sqf).
hotwash_fnc_killerHook = hotwash_ace_fnc_killer;
["hotwash_started", { _this call hotwash_ace_fnc_start }] call CBA_fnc_addEventHandler;
["hotwash_stopping", {
    if (hotwash_ace_run == "") exitWith {};
    // the last wounds, then nothing more for this run
    [true] call hotwash_ace_fnc_poll;
    [hotwash_ace_pfh] call CBA_fnc_removePerFrameHandler;
    hotwash_ace_run = "";
}] call CBA_fnc_addEventHandler;
["ace_unconscious", { _this call hotwash_ace_fnc_uncon }] call CBA_fnc_addEventHandler;
