#include "..\script_component.hpp"
// A man's treatments, server only: [unit, flush] call hotwash_ace_fnc_treat, when ACE's log of him
// changed or one still waits. The log says what and by whom (a name); the part and the item come
// from what changed at him (fnc_body, the triage card) within 1 s, if that is one. Each goes to the extension
// as a "treat" record (docs/format.md, "Treatments"), which joins it with what the medic's machine
// tells. flush: nothing waits any longer (he died, the run ends).
params ["_unit", ["_flush", false]];
private _log = _unit getVariable ["ace_medical_log_activity", []];
private _changes = _unit getVariable "hotwash_ace_ch";
private _pending = _unit getVariable "hotwash_ace_pd";
private _old = _unit getVariable "hotwash_ace_log";
if (_old isEqualType 0) then { _old = [] };
private _new = [_old, _log] call hotwash_ace_fnc_logNew;
if (_new isNotEqualTo []) then {
    // A copy: on his own machine ACE changes the array in place.
    _unit setVariable ["hotwash_ace_log", +_log];
    private _card = _unit getVariable ["ace_medical_triageCard", []];
    private _had = createHashMapFromArray ((_unit getVariable "hotwash_ace_card") apply { [_x select 0, _x select 1] });
    {
        _x params ["_item", "_count"];
        private _what = hotwash_ace_items getOrDefault [toLowerANSI _item, ""];
        if (_what != "" && { _count > (_had getOrDefault [_item, 0]) }) then { _changes pushBack [time, _what, _item, false] };
    } forEach _card;
    _unit setVariable ["hotwash_ace_card", +_card];
    {
        _x params ["_key", "", ["_args", []]];
        private _what = hotwash_ace_logged getOrDefault [toLowerANSI _key, ""];
        if (_what != "") then {
            private _name = _args param [0, ""];
            private _medics = allUnits select {
                alive _x && { _x distance _unit < 10 } && { (_x getVariable ["ACE_NameRaw", ""]) == _name }
            };
            private _medic = if (count _medics == 1) then { [_medics select 0] call hotwash_fnc_id } else { 0 };
            _pending pushBack [time, NOW_MS, _what, _medic, ""];
        };
    } forEach _new;
};
[_unit] call hotwash_ace_fnc_body;
if (_pending isEqualTo []) exitWith {};

// ACE's full heal takes tourniquets off too: that is no treatment of its own.
private _wounds = _unit getVariable ["ace_medical_openWounds", 0];
private _healed = !(_wounds isEqualType 0) && { count _wounds == 0 }
    && { (_unit getVariable ["ace_medical_bloodVolume", 6]) >= 6 }
    && { (_unit getVariable ["ace_medical_pain", 0]) == 0 };
private _u = [_unit] call hotwash_fnc_id;
private _wait = _pending select {
    _x params ["_since", "_t", "_what", "_medic", "_part"];
    private _isOver = _flush || { time - _since >= 1 };
    private _row = ["treat", _t, _u, nil, _what, nil, nil];
    if (_medic > 0) then { _row set [3, _medic] };
    private _isReady = true;
    switch (_what) do {
        case "cpr";
        case "full_heal": {};
        case "stitch": { _row set [6, _part] };
        case "tourniquet_off": {
            _row set [6, _part];
            _isReady = _isOver || _healed;
            if (_healed) then { _row = [] };
        };
        default {
            private _fit = _changes select { (_x select 1) == _what && { abs ((_x select 0) - _since) <= 1 } };
            // One that no other treatment took; two bandages in one read share theirs.
            private _free = _fit select { !(_x select 3) };
            if (_free isEqualTo [] && _isOver) then { _free = _fit select { (_x select 0) - _since < 0.001 } };
            private _which = _free apply { _x select 2 };
            _which = _which arrayIntersect _which;
            _isReady = _isOver || { _which isNotEqualTo [] };
            if (count _which == 1) then {
                (_free select 0) set [3, true];
                _row set [[6, 5] select (_what in ["medicine", "iv"]), _which select 0];
            };
            if (_what == "tourniquet") then { _row set [5, "ACE_tourniquet"] };
            if (_what == "splint") then { _row set [5, "ACE_splint"] };
        };
    };
    if (_isReady && { _row isNotEqualTo [] }) then { hotwash_events pushBack _row };
    !_isReady
};
_unit setVariable ["hotwash_ace_pd", _wait];
_unit setVariable ["hotwash_ace_ch", _changes select { time - (_x select 0) <= 2 }];
