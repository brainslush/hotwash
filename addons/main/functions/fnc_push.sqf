#include "..\script_component.hpp"
// Hand the queued frames and records to the extension as one batch (push, docs/format.md "Push
// batch"). The extension queues it for its writer thread and never waits: "full" means it
// dropped the batch (counted there and in hotwash_cost). Objects created since the last push are
// recorded first, posed by now (one already gone is dropped). A recorded simple object gets no
// EntityDeleted: one that is null now is written as deleted here.
hotwash_lastPush = time;
// Only what was taken leaves the queue: a caller in scheduled code may be suspended in between.
private _new = +hotwash_objNew;
hotwash_objNew deleteRange [0, count _new];
{ [_x] call hotwash_fnc_obj } forEach _new;
private _gone = hotwash_simple select { isNull (_x select 0) };
if (_gone isNotEqualTo []) then {
    private _tms = NOW_MS;
    { hotwash_events pushBack ["objgone", _tms, _x select 1, "deleted"] } forEach _gone;
    hotwash_simple = hotwash_simple select { !isNull (_x select 0) };
};
// Shots whose projectile is gone without a HitPart or Explode (fnc_fired): out without an impact.
private _done = [];
{ if (isNull (_y select 1)) then { _done pushBack _x } } forEach hotwash_shots;
{ hotwash_events pushBack ((hotwash_shots deleteAt _x) select 0) } forEach _done;
if (hotwash_tracks isEqualTo [] && { hotwash_events isEqualTo [] }) exitWith {};
private _tb = diag_tickTime;
private _batch = str [NOW_MS, hotwash_tracks, hotwash_events];
hotwash_tracks = [];
hotwash_events = [];
private _tc = diag_tickTime;
(EXT callExtension ["push", [_batch]]) params ["_res", "_code"];
hotwash_cost set [11, (hotwash_cost select 11) + diag_tickTime - _tb];
hotwash_cost set [12, (hotwash_cost select 12) + diag_tickTime - _tc];
hotwash_cost set [4, (hotwash_cost select 4) + 1];
if (_res == "full") then { hotwash_cost set [5, (hotwash_cost select 5) + 1] };
if (_code != 0 && { !(missionNamespace getVariable ["hotwash_pushFailed", false]) }) then {
    hotwash_pushFailed = true;
    diag_log text format ["[hotwash] push failed code=%1 %2", _code, _res];
};
