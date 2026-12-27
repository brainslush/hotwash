#include "script_component.hpp"
// Auto start (design 6.1), server only: once the settings are final (CBA_settingsInitialized, the
// frame after postInit, so a mission's initServer.sqf has begun) and hotwash_enabled is on, the run
// starts as soon as hotwash_minPlayers players are in (headless clients not counted; 0: at once),
// checked every second. A mission that started its own run (hotwash_fnc_start) keeps it.
// A client with the mod records its own men instead (fnc_clientInit).
if (!isServer) exitWith { call AFUNC(clientInit) };
["CBA_settingsInitialized", {
    if !(missionNamespace getVariable ["hotwash_enabled", false]) exitWith {
        diag_log text "[hotwash] not recording: hotwash_enabled is off";
    };
    if (hotwash_minPlayers <= 0) exitWith { [] call AFUNC(start) };
    [{
        params ["", "_handle"];
        if (missionNamespace getVariable ["hotwash_on", false]) exitWith {
            [_handle] call CBA_fnc_removePerFrameHandler;
        };
        if (count (allPlayers - entities "HeadlessClient_F") >= hotwash_minPlayers) then {
            [_handle] call CBA_fnc_removePerFrameHandler;
            [] call AFUNC(start);
        };
    }, 1] call CBA_fnc_addPerFrameHandler;
}] call CBA_fnc_addEventHandler;
