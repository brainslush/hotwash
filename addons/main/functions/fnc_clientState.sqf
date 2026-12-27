#include "..\script_component.hpp"
// On a client: the server's word on this machine:
// ["on", from] it records its own men from that mission time on, s. Come after that time (nobody
//     recorded them since), it asks for a later one.
// ["off", heard] the server took them back: it heard nothing for 10 s. Announce again, but after three
//     times in a run without the server ever hearing a row message, give up: a mission's
//     CfgRemoteExec may let the hello through and not the rows, and each try costs 10 s of them.
// ["refused"] not in this run (another protocol number, or nothing records).
params ["_state", "_arg"];
if (isServer || { remoteExecutedOwner != 2 } || { hotwash_clRun == "" }) exitWith {};
if (_state == "on") exitWith {
    if (hotwash_clRec) exitWith {};
    private _from = _arg;
    private _late = CLIENT_NOW - _from;
    if (_late > 0) exitWith {
        diag_log text format ["[hotwash] the server's answer came %1 s late: asking again", _late];
        // Twice what this answer took, so that a slow connection gets there.
        [1, 2 * (_late + 2)] call hotwash_fnc_clientHello;
    };
    // What fnc_shot and fnc_shotEnd use on the server.
    hotwash_run = hotwash_clRun;
    hotwash_events = [];
    hotwash_shots = createHashMap;
    hotwash_shotN = missionNamespace getVariable ["hotwash_shotN", 0];
    hotwash_ammoExplodes = createHashMap;
    hotwash_cost = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    hotwash_clFrom = _from;
    hotwash_clPushes = 0;
    hotwash_clRec = true;
    hotwash_clPfh = [hotwash_fnc_clientPush, 1] call CBA_fnc_addPerFrameHandler;
    ["hotwash_client_on", [hotwash_clRun]] call CBA_fnc_localEvent;
    diag_log text format ["[hotwash] this machine records its own men from %1 s", _from];
};
call hotwash_fnc_clientDrop;
diag_log text format ["[hotwash] the server records this machine's men (%1)", _state];
if (_state != "off") exitWith {};
hotwash_clDeaf = [hotwash_clDeaf + 1, 0] select _arg;
if (hotwash_clDeaf >= 3) exitWith {
    diag_log text "[hotwash] nothing of this machine reaches the server (CfgRemoteExec?): given up for this run";
};
[{ if (_this == hotwash_clGen) then { [1] call hotwash_fnc_clientHello } }, hotwash_clGen, 5] call CBA_fnc_waitAndExecute;
