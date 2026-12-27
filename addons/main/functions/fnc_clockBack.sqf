#include "..\script_component.hpp"
// On a client: the server's answer to fnc_clock, [this machine's clock when it asked, the mission's
// time there]. Taken as the middle of the round trip; the shortest round trip of the last 60 s
// is the most exact and is the one in use. An answer is wrong by half its round trip at most, and a
// server frame: an older one that cannot be true together with the new one is dropped. So the
// time of a standing mission clock (a briefing) or a server hitch does not stay in use.
params ["_asked", "_time"];
if (isServer || { remoteExecutedOwner != 2 }) exitWith {};
private _now = diag_tickTime;
private _trip = _now - _asked;
private _offset = _time - (_asked + _now) / 2;
hotwash_clClock = hotwash_clClock select {
    _x params ["_at", "_oldTrip", "_oldOffset"];
    _now - _at <= 60 && { abs (_oldOffset - _offset) <= (_oldTrip + _trip) / 2 + 0.1 }
};
hotwash_clClock pushBack [_now, _trip, _offset];
private _best = hotwash_clClock select 0;
{ if ((_x select 1) < (_best select 1)) then { _best = _x } } forEach hotwash_clClock;
hotwash_clOffset = _best select 2;
