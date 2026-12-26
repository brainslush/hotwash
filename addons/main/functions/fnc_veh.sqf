#include "..\script_component.hpp"
// The movement rule for one vehicle: the men's rule on position, heading and damage, and at once
// when its crew changes (a vs record with the crew; the crew's roles are read only then).
params ["_v", "_t", "_tms", ["_force", false]];
private _id = (_v getVariable ["hotwash_u", ["", 0]]) select 1;
private _p = getPosATL _v;
private _h = round getDir _v;
private _d = damage _v;
(velocity _v) params ["_vx", "_vy"];
private _men = crew _v;
private _last = _v getVariable "hotwash_last";
private _send = _force || { isNil "_last" } || {
    _last params ["_lt", "_lx", "_ly", "_lh", "_ld", "_lvx", "_lvy", "_lc"];
    private _dt = _t - _lt;
    private _ex = (_p select 0) - (_lx + _lvx * _dt);
    private _ey = (_p select 1) - (_ly + _lvy * _dt);
    _dt >= hotwash_gap
        || { _ex * _ex + _ey * _ey >= hotwash_dev2 }
        || { abs ((_h - _lh + 540) % 360 - 180) >= hotwash_turn }
        || { abs (_d - _ld) >= hotwash_dmg } || { _men isNotEqualTo _lc }
};
if (_send) then {
    private _crew = (fullCrew [_v, "", false]) apply {
        private _r = (_x select 0) getVariable ["hotwash_u", ["", 0]];
        [if ((_r select 0) == hotwash_run) then { _r select 1 } else { [_x select 0] call hotwash_fnc_unit }, toLower (_x select 1)]
    };
    _v setVariable ["hotwash_last", [_t, _p select 0, _p select 1, _h, _d, _vx, _vy, _men]];
    hotwash_events pushBack ["vs", _tms, _id, _p select 0, _p select 1, _p select 2, _h, _d, _vx, _vy, _crew];
};
