#include "..\script_component.hpp"
// Every 0.5 s while recording (server, or a client that records): the wounds of every man this machine knows (its own and remote), from
// the shared ace_medical_openWounds (fnc_wound). A man is dropped once dead: his last wounds are
// read by fnc_death (ace_killed; a remote man's wounds arrive before it, ACE sets them before
// setDead) and by fnc_hit's next frame read. Its time goes into hotwash_ace_cost [polls, s, longest s]
// and the core's handler time (hotwash_cost 3, so core.server's rec_ms counts it).
if (hotwash_ace_run == "") exitWith {};
private _t0 = diag_tickTime;
// A man not yet seen this run: fnc_wound only once ACE made his wounds (no call for the others;
// the call per man cost ~0.7 ms a poll at 140 men).
{
    if ((_x getVariable ["hotwash_ace_r", ""]) != hotwash_ace_run && { !((_x getVariable ["ace_medical_openWounds", 0]) isEqualType 0) }) then {
        [_x] call hotwash_ace_fnc_wound;
    };
} forEach allUnits;
// The unchanged test of fnc_wound inline (no call for a man whose wounds did not change).
hotwash_ace_watch = hotwash_ace_watch select {
    !isNull _x && { alive _x } && {
        if !((_x getVariable "ace_medical_openWounds") isEqualTo (_x getVariable "hotwash_ace_w")
            && { (_x getVariable ["ace_medical_bandagedWounds", 0]) isEqualTo (_x getVariable ["hotwash_ace_b", 0]) }) then {
            [_x] call hotwash_ace_fnc_wound;
        };
        true
    }
};
private _dt = diag_tickTime - _t0;
hotwash_ace_cost set [0, (hotwash_ace_cost select 0) + 1];
hotwash_ace_cost set [1, (hotwash_ace_cost select 1) + _dt];
hotwash_ace_cost set [2, (hotwash_ace_cost select 2) max _dt];
if (!isNil "hotwash_cost") then { hotwash_cost set [3, (hotwash_cost select 3) + _dt] };
