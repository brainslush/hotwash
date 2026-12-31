#include "..\script_component.hpp"
// Part of the poll (fnc_poll), server only: [men, flush] call hotwash_ace_fnc_care, the men whose
// care the server follows (fnc_careOn) and whose turn it is; gives back those it follows on.
// ACE's log of a man and what else is cheap to compare; his whole state is read only when that or his
// wounds (fnc_wound) changed. flush: the last poll of the run.
// hotwash_ace_q of a man: [tourniquets, arrest, when his state is to be read (0: not), vitals when].
// Every value has a default: in SQF an array with a nil in it is not equal to itself.
params ["_men", "_flush"];
_men select {
    if (alive _x) then {
        private _q = _x getVariable "hotwash_ace_q";
        private _on = _x getVariable ["ace_medical_tourniquets", 0];
        private _arrest = _x getVariable ["ace_medical_inCardiacArrest", false];
        if !(_on isEqualTo (_q select 0) && { _arrest isEqualTo (_q select 1) }) then {
            // A copy: on his own machine ACE changes the array in place.
            _q set [0, +_on];
            _q set [1, _arrest];
            _q set [2, time];
        };
        if !((_x getVariable ["ace_medical_log_activity", 0]) isEqualTo (_x getVariable "hotwash_ace_log")
            && { !_flush }
            && { (_x getVariable "hotwash_ace_pd") isEqualTo [] }) then {
            [_x, _flush] call hotwash_ace_fnc_treat;
        } else {
            if (_q select 2 > 0 && { time >= _q select 2 }) then {
                _q set [2, 0];
                [_x] call hotwash_ace_fnc_body;
            };
        };
        if (time >= _q select 3) then {
            _q set [3, time + 20];
            [_x] call hotwash_ace_fnc_vitals;
        };
        true
    } else {
        if (!isNull _x) then { [_x, true] call hotwash_ace_fnc_treat };
        false
    }
}
