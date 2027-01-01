#include "..\script_component.hpp"
// Map markers (core.marker, design 6.2). The server's MarkerCreated, MarkerUpdated and
// MarkerDeleted fire for global markers made by the server, a headless client or a player
// (capture probe 2026-11-26); a marker local to a client fires only there (not recorded). One
// local to the server (createMarkerLocal) fires like a global one and cannot be told apart (the
// handlers' _local is "changed on this machine"): it is recorded too.
//   ["create", name, channel, owner]  MarkerCreated: owner and channel kept, the row by the flush
//   ["update", name]                  MarkerUpdated: noted, the row by the flush; while the create
//                                     waits, its state is kept up to date
//   ["delete", name]                  MarkerDeleted: a delete row at once with the last state
//                                     written (the marker's commands return nothing by then)
//   ["scan"]                          the start: every marker as if made now, owner null
//   ["flush"]                         before each push
//   ["flush", "all"]                  at the stop: also creates that have not waited long enough
// A script makes a marker and sets its type, text and position in the same frame, after
// MarkerCreated fired: so the create row waits for the next flush and has the state then, at the
// time of the create event (a marker deleted before that flush gets the state of its last update
// event). The create waits for a flush at least 10 frames later: missions often hide a marker a frame or
// a few after they made it, or in the init that runs as the recording starts, and nobody saw it then.
// An update is written by the flush too, with the marker's state then, at the time of its
// last update event, and only when the state changed: a script moving a marker every frame gives
// one row a second, not one a frame. hotwash_markers: name -> [owner id (0 unknown), channel, state];
// hotwash_markerDirty: name -> [time (ms string) of its create or last update event, create pending,
// frame of that create].
params ["_op", ["_name", ""], ["_channel", -1], ["_owner", objNull]];
private _t0 = diag_tickTime;
private _chan = {
    if (_this < 0) exitWith { "script" };
    if (_this <= 5) exitWith { ["global", "side", "command", "group", "vehicle", "direct"] select _this };
    format ["custom%1", _this - 5]
};
// [type, colour, text, shape, size x, size y, dir, x, y, alpha, brush, polyline]
private _state = {
    (markerSize _this) params ["_sx", "_sy"];
    (markerPos _this) params ["_px", "_py"];
    [markerType _this, markerColor _this, markerText _this, markerShape _this, _sx, _sy, markerDir _this, _px, _py,
        markerAlpha _this, markerBrush _this, markerPolyline _this]
};
// The row: poly (the last column before src and arrived) left out (null) unless a polyline.
private _row = {
    params ["_tms", "_m", "_what", "_known"];
    _known params ["_oid", "_ch", "_st"];
    private _r = ["marker", _tms, _m, _what, [_oid, nil] select (_oid == 0), _ch] + (_st select [0, 11]);
    if ((_st select 3) == "POLYLINE") then { _r pushBack (_st select 11) };
    hotwash_events pushBack _r;
};
switch (_op) do {
    case "create": {
        hotwash_markers set [_name, [[_owner] call hotwash_fnc_unit, _channel call _chan, _name call _state]];
        hotwash_markerDirty set [_name, [NOW_MS, true, diag_frameNo]];
    };
    case "update": {
        if ((hotwash_markerDirty getOrDefault [_name, ["", false]]) select 1) then {
            // For a delete before its create is written.
            (hotwash_markers get _name) set [2, _name call _state];
        } else {
            hotwash_markerDirty set [_name, [NOW_MS, false, 0]];
        };
    };
    case "delete": {
        private _dirty = hotwash_markerDirty deleteAt _name;
        private _known = hotwash_markers deleteAt _name;
        if (isNil "_known") exitWith {};
        if (!isNil "_dirty" && { _dirty select 1 }) then { [_dirty select 0, _name, "create", _known] call _row };
        [NOW_MS, _name, "delete", _known] call _row;
    };
    case "scan": {
        private _tms = NOW_MS;
        {
            hotwash_markers set [_x, [0, (markerChannel _x) call _chan, _x call _state]];
            hotwash_markerDirty set [_x, [_tms, true, diag_frameNo]];
        } forEach allMapMarkers;
    };
    case "flush": {
        if (count hotwash_markerDirty == 0) exitWith {};
        private _waiting = createHashMap;
        {
            _y params ["_tms", "_create", "_frame"];
            if (_create && { _name != "all" } && { diag_frameNo - _frame < 10 }) then {
                _waiting set [_x, _y];
                continue;
            };
            private _known = hotwash_markers get _x;
            // Unknown: a marker the server never saw created.
            if (!isNil "_known") then {
                private _st = _x call _state;
                if (_create || { _st isNotEqualTo (_known select 2) }) then {
                    _known set [2, _st];
                    [_tms, _x, ["update", "create"] select _create, _known] call _row;
                };
            };
        } forEach hotwash_markerDirty;
        hotwash_markerDirty = _waiting;
    };
};
// The scan and the flush run in the start and the tick, timed there.
if (_op in ["create", "update", "delete"]) then { hotwash_cost set [3, (hotwash_cost select 3) + diag_tickTime - _t0] };
