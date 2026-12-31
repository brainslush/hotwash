#include "..\script_component.hpp"
// EntityRespawned, [new, old], on the server and a client that records: the engine gives the new man
// every variable of the old one, ACE's and ours. ACE clears its own on his machine, some at once, its
// log 0.5 s later. So what he has now is known, no new wounds; his death is the old man's; and the
// server follows his care from 3 s on, when nothing of the old man is left.
params ["_unit"];
if (hotwash_ace_run == "") exitWith {};
{ _unit setVariable [_x, nil] } forEach ["hotwash_ace_dead", "hotwash_ace_hit", "hotwash_ace_begun", "hotwash_ace_q"];
_unit setVariable ["hotwash_ace_r", hotwash_ace_run];
_unit setVariable ["hotwash_ace_w", +(_unit getVariable ["ace_medical_openWounds", createHashMap])];
_unit setVariable ["hotwash_ace_b", +(_unit getVariable ["ace_medical_bandagedWounds", 0])];
_unit setVariable ["hotwash_ace_c", createHashMap];
ADD_TO_HALF(hotwash_ace_watch,_unit);
if (!isServer) exitWith {};
// Not a man to be taken on by fnc_poll or fnc_wound meanwhile.
_unit setVariable ["hotwash_ace_cr", hotwash_ace_run];
[{
    params ["_unit", "_run"];
    if (_run == hotwash_ace_run && { alive _unit }) then { [_unit, true] call hotwash_ace_fnc_careOn };
}, [_unit, hotwash_ace_run], 3] call CBA_fnc_waitAndExecute;
