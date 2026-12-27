#include "..\script_component.hpp"
// Once a second (fnc_tick, before the push): a core.owner row for each man whose owner changed,
// and a client that has said nothing for 10 s is taken off (fnc_clientOff).
private _tms = NOW_MS;
{
    private _own = owner _x;
    if (_own != (_x getVariable ["hotwash_own", -1])) then {
        _x setVariable ["hotwash_own", _own];
        hotwash_events pushBack ["owner", _tms, _x getVariable [hotwash_nv, 0], _own];
    };
} forEach hotwash_men;
{
    if (time - ((hotwash_clOn get _x) select 1) > 10) then {
        diag_log text format ["[hotwash] client %1 silent for 10 s: the server records its men", _x];
        [_x] call hotwash_fnc_clientOff;
    };
} forEach keys hotwash_clOn;
