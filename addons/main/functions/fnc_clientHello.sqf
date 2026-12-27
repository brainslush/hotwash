#include "..\script_component.hpp"
// On a client: measure the clock three times, then announce this machine; the server's answer is
// fnc_clientState's. Three tries of 12 s: a mission's CfgRemoteExec may block one of the calls, and
// then the server just goes on recording this machine's men.
// _lead: how many s ahead the server sets the moment of the change (fnc_hello).
params ["_try", ["_lead", 2]];
hotwash_clGen = hotwash_clGen + 1;
private _gen = hotwash_clGen;
{
    [{
        if (_this == hotwash_clGen) then { [diag_tickTime, clientOwner] remoteExecCall ["hotwash_fnc_clock", 2] };
    }, _gen, _x] call CBA_fnc_waitAndExecute;
} forEach [0, 0.5, 1];
[{
    params ["_gen", "_lead"];
    if (_gen != hotwash_clGen || { hotwash_clClock isEqualTo [] }) exitWith {};
    // hotwash_protocolTest: for the check (tools/probes/rec_check.sh PROTO).
    [missionNamespace getVariable ["hotwash_protocolTest", PROTOCOL],
        getText (configFile >> "CfgPatches" >> "hotwash_main" >> "versionStr"), clientOwner, _lead] remoteExecCall ["hotwash_fnc_hello", 2];
}, [_gen, _lead], 2] call CBA_fnc_waitAndExecute;
[{
    params ["_gen", "_try", "_lead"];
    if (_gen != hotwash_clGen || { hotwash_clRec }) exitWith {};
    if (_try < 3) then {
        [_try + 1, _lead] call hotwash_fnc_clientHello;
    } else {
        diag_log text "[hotwash] no answer from the server: it records this machine's men";
    };
}, [_gen, _try, _lead], 12 + _lead] call CBA_fnc_waitAndExecute;
