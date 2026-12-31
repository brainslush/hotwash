#include "..\script_component.hpp"
// The entries of ACE's medical log (at most 8, the oldest dropped) that came since it was read last:
//   [old, new] call hotwash_ace_fnc_logNew
// They are the shortest tail of new without which new is the end of old; all of new when nothing
// overlaps. A full list that repeats itself hides what was added.
params ["_old", "_new"];
private _n = count _new;
private _more = 0;
while {
    private _same = _n - _more;
    _more < _n && { (_new select [0, _same]) isNotEqualTo (_old select [(count _old - _same) max 0, _same]) }
} do { _more = _more + 1 };
_new select [_n - _more, _more]
