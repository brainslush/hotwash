#include "..\script_component.hpp"
// Shots whose projectile is gone without a HitPart or Explode (fnc_shot): out without an impact.
private _done = [];
{ if (isNull (_y select 1)) then { _done pushBack _x } } forEach hotwash_shots;
{ hotwash_events pushBack ((hotwash_shots deleteAt _x) select 0) } forEach _done;
