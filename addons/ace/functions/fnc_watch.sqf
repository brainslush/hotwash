#include "..\script_component.hpp"
// Compare wounds from now on, for run _run (the server's fnc_start; a client that records): every man's
// as they are now are taken as known (a man's wounds from before are not recorded), then the
// poll. A client watches all men too, not only its own: so it knows the wounds of a man it gets later.
params ["_run"];
hotwash_ace_run = _run;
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
