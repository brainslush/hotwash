#include "..\script_component.hpp"
// A man's new wounds, one ace.wound row each: his ace_medical_openWounds (shared to every machine
// at once: body part -> [[class, amount, bleeding, damage], ...], class = 10 * wound class id +
// size 0..2) against what this run saw last. A wound is the rise of a part's amount of one class
// (ACE merges a like wound into its entry; a bandage lowers it). A bandaged wound that reopens
// (ace_medical_treatment_fnc_handleBandageOpening) moves its amount from
// ace_medical_bandagedWounds (shared too, set just before openWounds) back into openWounds: a drop
// there is kept as a credit of its part and class (hotwash_ace_c, for 1.5 s: the two variables may
// arrive in two reads; a drop for stitching has no rise and runs out) and taken off the rise, so
// a reopening is no new wound. type: ACE's wound class name (ace_medical_damage_woundClassNames),
// severity: minor, medium or large (its size). shooter and ammo: from this machine's own
// ace_medical_woundReceived of the last 2 s (fnc_hit), else null (a remote unit's).
// From 0.25 s after his ace.death row (fnc_death) nothing more: the wounds of a corpse (shots
// into the body) are not his; the 0.25 s let the next frame's read of the lethal hit (fnc_hit)
// through.
// A man first seen in the run (hotwash_ace_r not this run) starts from no wounds: ACE makes the
// variable at a man's first wound (capture probe), so his first sight is that wound; the men who
// had wounds at the start were taken as they were by fnc_watch.
// Runs on the server and on a client that records. Both keep every man's wounds up to date, but only
// one writes a row: the client for its own men, the server for all others (CLIENT_HAS). So a man
// who changes machine is not written twice.
params ["_unit"];
if (hotwash_ace_run == "") exitWith {};
private _now = _unit getVariable "ace_medical_openWounds";
if (isNil "_now") exitWith {};
// bandagedWounds: 0 while ACE has not made it (no allocation on the unchanged path, fnc_poll).
private _band = _unit getVariable ["ace_medical_bandagedWounds", 0];
if ((_unit getVariable ["hotwash_ace_r", ""]) != hotwash_ace_run) then {
    _unit setVariable ["hotwash_ace_r", hotwash_ace_run];
    _unit setVariable ["hotwash_ace_w", createHashMap];
    _unit setVariable ["hotwash_ace_b", +_band];
    _unit setVariable ["hotwash_ace_c", createHashMap];
    ADD_TO_HALF(hotwash_ace_watch,_unit);
};
private _old = _unit getVariable "hotwash_ace_w";
private _oldBand = _unit getVariable ["hotwash_ace_b", 0];
// On the server his care is followed from his first wound on (fnc_care).
if (isServer && { (_unit getVariable ["hotwash_ace_cr", ""]) != hotwash_ace_run }) then { [_unit, false] call hotwash_ace_fnc_careOn };
// Nothing changed (most reads): no work. isEqualTo compares hash maps by content.
if (_now isEqualTo _old && { _band isEqualTo _oldBand }) exitWith {};
// His state is read at his next turn: what ACE changes with the wounds may arrive a moment later.
if (isServer) then { (_unit getVariable ["hotwash_ace_q", []]) set [2, time + 0.3] };
_unit setVariable ["hotwash_ace_w", +_now];
_unit setVariable ["hotwash_ace_b", +_band];
if (_band isEqualType 0) then { _band = createHashMap };
if (_oldBand isEqualType 0) then { _oldBand = createHashMap };
private _dead = _unit getVariable ["hotwash_ace_dead", ["", 0]];
if ((_dead select 0) == hotwash_ace_run && { time - (_dead select 1) > 0.25 }) exitWith {
    _unit setVariable ["hotwash_ace_hit", nil];
};
private _sum = {
    private _m = createHashMap;
    { _m set [_x select 0, (_m getOrDefault [_x select 0, 0]) + (_x select 1)] } forEach _this;
    _m
};
// Reopening credit: the drops of bandaged amounts, "part|class" -> [amount, time].
private _credit = _unit getVariable "hotwash_ace_c";
{ if (time - (_y select 1) > 1.5) then { _credit deleteAt _x } } forEach +_credit;
{
    private _part = _x;
    private _was = (_oldBand get _part) call _sum;
    private _is = (_band getOrDefault [_part, []]) call _sum;
    {
        private _d = _y - (_is getOrDefault [_x, 0]);
        if (_d > 0) then {
            private _k = format ["%1|%2", _part, _x];
            _credit set [_k, [((_credit getOrDefault [_k, [0]]) select 0) + _d, time]];
        };
    } forEach _was;
} forEach _oldBand;
private _new = [];
{
    private _part = _x;
    private _was = (_old getOrDefault [_part, []]) call _sum;
    {
        private _d = _y - (_was getOrDefault [_x, 0]);
        if (_d > 0) then {
            private _k = format ["%1|%2", _part, _x];
            private _c = (_credit getOrDefault [_k, [0]]) select 0;
            if (_c > 0) then {
                _credit set [_k, [(_c - _d) max 0, time]];
                _d = _d - _c;
            };
        };
        if (_d > 0.01) then {
            for "_i" from 1 to ((round _d) max 1) do { _new pushBack [_part, _x] };
        };
    } forEach (_y call _sum);
} forEach _now;
if (_new isEqualTo []) exitWith {};
if (if (isServer) then { CLIENT_HAS(_unit) } else { !CLIENT_OWNS(_unit) }) exitWith {
    _unit setVariable ["hotwash_ace_hit", nil];
};
private _tail = [];
private _hit = _unit getVariable ["hotwash_ace_hit", []];
if (_hit isNotEqualTo []) then {
    _unit setVariable ["hotwash_ace_hit", nil];
    _hit params ["_t", "_shooter", "_ammo"];
    if (time - _t < 2) then {
        _tail = [nil, _ammo];
        if (!isNull _shooter) then {
            _tail set [0, if (isServer) then { [_shooter] call hotwash_fnc_id } else { netId _shooter }];
        };
    };
};
private _names = missionNamespace getVariable ["ace_medical_damage_woundClassNames", []];
private _u = if (isServer) then { [_unit] call hotwash_fnc_id } else { netId _unit };
{
    _x params ["_part", "_class"];
    private _id = floor (_class / 10);
    private _row = [_u, toLowerANSI _part, _names param [_id, str _id],
        ["minor", "medium", "large"] param [_class mod 10, "unknown"]] + _tail;
    if (isServer) then {
        ["ace.wound", _row] call hotwash_fnc_record;
    } else {
        // Sent by fnc_clientPush (docs/format.md, "Client message").
        hotwash_events pushBack (["wound", CLIENT_MS] + _row);
    };
} forEach _new;
