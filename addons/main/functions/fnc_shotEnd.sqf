#include "..\script_component.hpp"
// A recorded projectile's first HitPart or Explode: its shot record, waiting in hotwash_shots since
// fnc_shot as [record, projectile, when], goes out with _pos (ASL) as its impact. Later events of the
// same projectile (more hit parts) find it gone. A projectile deleted first is the push's
// (fnc_push): its record goes out without an impact.
params ["_projectile", "_pos"];
private _t0 = diag_tickTime;
(_projectile getVariable ["hotwash_shot", []]) params [["_run", ""], ["_n", 0]];
_projectile setVariable ["hotwash_shot", nil];
if (!(missionNamespace getVariable ["hotwash_on", false]) && { !(missionNamespace getVariable ["hotwash_clRec", false]) }
    || { _run != hotwash_run }) exitWith {};
private _e = hotwash_shots deleteAt _n;
if (isNil "_e") exitWith {};
private _rec = _e select 0;
_rec append [_pos select 0, _pos select 1, _pos select 2];
hotwash_events pushBack _rec;
hotwash_cost set [3, (hotwash_cost select 3) + diag_tickTime - _t0];
