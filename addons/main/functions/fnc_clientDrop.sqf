#include "..\script_component.hpp"
// On a client: record no longer, and drop what is not sent.
hotwash_clGen = hotwash_clGen + 1;
if (!hotwash_clRec) exitWith {};
hotwash_clRec = false;
["hotwash_client_off", [hotwash_clRun]] call CBA_fnc_localEvent;
[hotwash_clPfh] call CBA_fnc_removePerFrameHandler;
hotwash_events = [];
hotwash_shots = createHashMap;
