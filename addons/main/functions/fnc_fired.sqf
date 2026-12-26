#include "..\script_component.hpp"
// FiredMan on a recorded man: a shot record from the projectile's start (the muzzle, ASL) and its
// direction. With a projectile the record waits in hotwash_shots for its end (fnc_shotEnd): the first
// HitPart or Explode fills impact_x/y/z; one deleted first (timed out in the air, out of range;
// the push finds its projectile null, fnc_push) and one still in flight at the stop are written
// without them (null). No Deleted handler: the push's sweep of the few shots in flight costs
// less than a handler on every projectile. Ammo without explosive (CfgAmmo explosive 0: plain
// bullets) never explodes: it gets no Explode handler (looked up once per ammo class); an
// explosive bullet keeps it.
params ["_unit", "_weapon", "", "", "_ammo", "", "_projectile"];
if !(missionNamespace getVariable ["hotwash_on", false]) exitWith {};
private _t0 = diag_tickTime;
private _none = isNull _projectile;
private _p = [getPosASL _projectile, eyePos _unit] select _none;
private _v = [velocity _projectile, _unit weaponDirection _weapon] select _none;
_v params ["_vx", "_vy", "_vz"];
private _az = ((_vx atan2 _vy) + 360) % 360;
private _el = _vz atan2 (sqrt (_vx * _vx + _vy * _vy));
private _u = _unit getVariable [hotwash_nv, 0];
if (_u == 0) then { _u = [_unit] call hotwash_fnc_unit };
private _rec = ["shot", NOW_MS, _u, _weapon, _ammo, _p select 0, _p select 1, _p select 2, _az, _el];
if (_none) then {
    hotwash_events pushBack _rec;
} else {
    hotwash_shotN = hotwash_shotN + 1;
    hotwash_shots set [hotwash_shotN, [_rec, _projectile]];
    // With the run's id, so a projectile outliving its run is left alone.
    _projectile setVariable ["hotwash_shot", [hotwash_run, hotwash_shotN]];
    _projectile addEventHandler ["HitPart", { [_this select 0, _this select 3] call hotwash_fnc_shotEnd }];
    if (hotwash_ammoExplodes getOrDefaultCall [_ammo, {
        (getNumber (configFile >> "CfgAmmo" >> _ammo >> "explosive")) > 0
    }, true]) then {
        _projectile addEventHandler ["Explode", { [_this select 0, _this select 1] call hotwash_fnc_shotEnd }];
    };
};
hotwash_cost set [3, (hotwash_cost select 3) + diag_tickTime - _t0];
