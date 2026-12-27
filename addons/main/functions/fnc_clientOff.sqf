#include "..\script_component.hpp"
// A client no longer records: [machine, tell it] call hotwash_fnc_clientOff. The server records its men
// from now on (until: later rows of it are dropped); core.client's off is at its last message, so
// what may be missing reads as not complete (1 ms after its on when it sent nothing, so their order is
// plain). The client is told whether anything of it came at all.
params ["_m", ["_tell", true]];
private _c = hotwash_clOn deleteAt _m;
if (isNil "_c") exitWith {};
_c params ["_from", "_last", "_uid", "_version"];
hotwash_events pushBack ["client", (_last * 1000 + parseNumber (_last <= _from)) toFixed 0, _m, _uid, _version, "off"];
hotwash_events pushBack ["until", _m, NOW_MS];
// At once: the extension knows it before a late message comes.
call hotwash_fnc_push;
if (_tell) then { ["off", _last > _from] remoteExecCall ["hotwash_fnc_clientState", _m] };
