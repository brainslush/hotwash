#include "..\script_component.hpp"
// Server load (core.server, design 6.2), from fnc_tick every 10 s of mission time (hotwash_srvNext):
// fps, diag_fpsMin, units, groups, and the recorder's own ms since the last row (ticks and event
// handlers, hotwash_cost 1 and 3). The schedule keeps its 10 s steps; a stall longer than a step
// starts it again from now.
params ["_t", "_tms"];
hotwash_srvNext = hotwash_srvNext + 10;
if (hotwash_srvNext <= _t) then { hotwash_srvNext = _t + 10 };
private _cost = (hotwash_cost select 1) + (hotwash_cost select 3);
hotwash_events pushBack ["server", _tms, diag_fps, diag_fpsMin, count allUnits, count allGroups, (_cost - hotwash_srvCost) * 1000];
hotwash_srvCost = _cost;
