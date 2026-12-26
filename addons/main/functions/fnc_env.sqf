#include "..\script_component.hpp"
// Environment (core.env, design 6.2), from fnc_tick at the start and every 60 s of mission time
// (hotwash_envNext): overcast, rain, fog, wind east and north (m/s), sunOrMoon, dayTime (hours).
params ["_t", "_tms"];
hotwash_envNext = hotwash_envNext + 60;
if (hotwash_envNext <= _t) then { hotwash_envNext = _t + 60 };
wind params ["_wx", "_wy"];
hotwash_events pushBack ["env", _tms, overcast, rain, fog, _wx, _wy, sunOrMoon, dayTime];
