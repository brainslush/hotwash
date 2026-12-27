#include "..\script_component.hpp"
// On a client that records, once a second: its rows to the server as one text (docs/format.md, "Client
// message"), an empty one too (the server takes silence for a dead machine). The clock again
// every 10 s.
call hotwash_fnc_shotSweep;
// A projectile that is still there after 15 s (a placed mine, smoke): its shot goes without an
// impact, or it would be lost with this machine or at the run's end.
private _long = [];
{ if (diag_tickTime - (_y select 2) > 15) then { _long pushBack _x } } forEach hotwash_shots;
{ hotwash_events pushBack ((hotwash_shots deleteAt _x) select 0) } forEach _long;
private _text = str hotwash_events;
hotwash_events = [];
[_text, clientOwner] remoteExecCall ["hotwash_fnc_clientData", 2];
hotwash_clPushes = hotwash_clPushes + 1;
if (hotwash_clPushes % 10 == 0) then { [diag_tickTime, clientOwner] remoteExecCall ["hotwash_fnc_clock", 2] };
