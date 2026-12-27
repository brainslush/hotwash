#include "..\script_component.hpp"
// On a client, once a second (fnc_clientInit): the server records run [run id, protocol], or [] none.
// What this machine still has of the run before is dropped; for a new run it announces itself.
params [["_live", [], [[]]]];
_live params [["_run", "", [""]]];
if (_run == hotwash_clRun) exitWith {};
call hotwash_fnc_clientDrop;
hotwash_clRun = _run;
hotwash_clDeaf = 0;
if (_run != "") then { [1] call hotwash_fnc_clientHello };
