#include "..\script_component.hpp"
// Every 0.5 s while recording (server, or a client that records): the wounds of every man this machine knows (its own and remote), from
// the shared ace_medical_openWounds (fnc_wound), and on the server his care (fnc_care). Each man is
// looked at once a second: the men are in two halves that take turns, for the time it takes. A man is
// dropped once dead: his last wounds are
// read by fnc_death (ace_killed; a remote man's wounds arrive before it, ACE sets them before
// setDead) and by fnc_hit's next frame read. Its time goes into hotwash_ace_cost [polls, s, longest s, of it s for care]
// and the core's handler time (hotwash_cost 3, so core.server's rec_ms counts it).
// flush: the last poll of the run, of all men.
params [["_flush", false]];
if (hotwash_ace_run == "") exitWith {};
private _t0 = diag_tickTime;
hotwash_ace_turn = 1 - hotwash_ace_turn;
// A man not yet seen this run: fnc_wound only once ACE made his wounds (no call for the others;
// the call per man cost ~0.7 ms a poll at 140 men), his care also when he was treated without any.
if (hotwash_ace_turn == 0 || _flush) then {
    {
        if ((_x getVariable ["hotwash_ace_r", ""]) != hotwash_ace_run) then {
            if !((_x getVariable ["ace_medical_openWounds", 0]) isEqualType 0) exitWith { [_x] call hotwash_ace_fnc_wound };
            if (isServer && { !((_x getVariable ["ace_medical_log_activity", 0]) isEqualType 0) }
                && { (_x getVariable ["hotwash_ace_cr", ""]) != hotwash_ace_run }) then {
                [_x, false] call hotwash_ace_fnc_careOn;
            };
        };
    } forEach allUnits;
};
private _halves = [[hotwash_ace_turn], [0, 1]] select _flush;
// The unchanged test of fnc_wound inline (no call for a man whose wounds did not change).
{
    hotwash_ace_watch set [_x, (hotwash_ace_watch select _x) select {
        !isNull _x && { alive _x } && {
            if !((_x getVariable "ace_medical_openWounds") isEqualTo (_x getVariable "hotwash_ace_w")
                && { (_x getVariable ["ace_medical_bandagedWounds", 0]) isEqualTo (_x getVariable ["hotwash_ace_b", 0]) }) then {
                [_x] call hotwash_ace_fnc_wound;
            };
            true
        }
    }];
} forEach _halves;
if (isServer) then {
    private _t1 = diag_tickTime;
    { hotwash_ace_care set [_x, [hotwash_ace_care select _x, _flush] call hotwash_ace_fnc_care] } forEach _halves;
    hotwash_ace_cost set [3, (hotwash_ace_cost select 3) + diag_tickTime - _t1];
};
private _dt = diag_tickTime - _t0;
hotwash_ace_cost set [0, (hotwash_ace_cost select 0) + 1];
hotwash_ace_cost set [1, (hotwash_ace_cost select 1) + _dt];
hotwash_ace_cost set [2, (hotwash_ace_cost select 2) max _dt];
if (!isNil "hotwash_cost") then { hotwash_cost set [3, (hotwash_cost select 3) + _dt] };
