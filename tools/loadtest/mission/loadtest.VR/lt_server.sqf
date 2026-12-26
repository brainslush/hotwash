// Throwaway: the load test's server. Windows: per path and rate, lt_on s on, then lt_off s off.
// Lines: [hotwashlt] win (server per window and phase), [hotwashlt] sent (each client, per on window),
// [hotwashlt] recv (the extension, per window). tools/loadtest/summary.py reads them.
diag_log text format ["[hotwashlt] ext %1 listen %2", (lt_ext callExtension ["version", []]) select 0, (lt_ext callExtension ["listen", [lt_port]]) select 0];
[] spawn { while { true } do { lt_ext callExtension ["clock", [serverTime toFixed 3]]; sleep 1; }; };

lt_w = 0; lt_seq = 0; lt_buf = []; lt_maxDt = 0;
lt_hT = 0; lt_hN = 0; lt_iT = 0; lt_iN = 0; lt_fT = 0; lt_fN = 0;
lt_ready = []; lt_watched = 0;
addMissionEventHandler ["EachFrame", { if (diag_deltaTime > lt_maxDt) then { lt_maxDt = diag_deltaTime; }; }];

lt_fnc_ready = { params ["_o"]; lt_ready pushBackUnique _o; };
// path 1: the server's own FiredMan handler on the AI of the headless clients, one record per shot
lt_fnc_fired = {
    private _t0 = diag_tickTime;
    params ["_u", "_weapon", "", "", "_ammo"];
    lt_buf pushBack [serverTime toFixed 3, _u getVariable ["lt_src", 0], lt_seq, lt_w, _u getVariable ["lt_name", ""], _weapon, _ammo, getPosASL _u];
    lt_seq = lt_seq + 1;
    lt_hT = lt_hT + (diag_tickTime - _t0); lt_hN = lt_hN + 1;
};
lt_fnc_watch = {
    params ["_units", "_src"];
    { _x setVariable ["lt_src", _src]; _x setVariable ["lt_name", format ["hc%1_u%2", _src, _forEachIndex]]; _x addEventHandler ["FiredMan", lt_fnc_fired]; } forEach _units;
    lt_watched = lt_watched + 1;
};
// path 1's push: once a second, str of the batch and one callExtension (as the recorder does)
[] spawn { while { true } do { sleep 1; isNil {
    if !(lt_buf isEqualTo []) then {
        private _t0 = diag_tickTime;
        private _b = lt_buf; lt_buf = [];
        lt_ext callExtension ["ingest", [str _b]];
        lt_fT = lt_fT + (diag_tickTime - _t0); lt_fN = lt_fN + 1;
    };
}; }; };
// path 2: one string per client per second, handed unparsed to the extension
lt_fnc_ingest = { private _t0 = diag_tickTime; lt_ext callExtension ["ingest", [_this select 0]]; lt_iT = lt_iT + (diag_tickTime - _t0); lt_iN = lt_iN + 1; };
// path 2 for section 6.6: the client sends the array; the server does str (S) or the array form (A)
lt_fnc_ingestS = { private _t0 = diag_tickTime; lt_ext callExtension ["ingest", [str (_this select 0)]]; lt_iT = lt_iT + (diag_tickTime - _t0); lt_iN = lt_iN + 1; };
lt_fnc_ingestA = { private _t0 = diag_tickTime; lt_ext callExtension ["ingest", [_this select 0]]; lt_iT = lt_iT + (diag_tickTime - _t0); lt_iN = lt_iN + 1; };

lt_fnc_mark = { [diag_tickTime, diag_frameNo, (lt_ext callExtension ["cpu", []]) select 0] };
lt_fnc_reset = { lt_hT = 0; lt_hN = 0; lt_iT = 0; lt_iN = 0; lt_fT = 0; lt_fN = 0; lt_maxDt = 0; call lt_fnc_mark };
lt_fnc_win = {
    params ["_w", "_path", "_rate", "_phase", "_m0"];
    private _m1 = call lt_fnc_mark;
    diag_log text format ["[hotwashlt] win w=%1 path=%2 rate=%3 phase=%4 hcs=%5 dur=%6 frames=%7 maxdt=%8 hT=%9 hN=%10 iT=%11 iN=%12 fT=%13 fN=%14 cpu0=%15 cpu1=%16 units=%17 t=%18",
        _w, _path, _rate, _phase, count lt_ready, ((_m1 select 0) - (_m0 select 0)) toFixed 3, (_m1 select 1) - (_m0 select 1), lt_maxDt toFixed 4,
        lt_hT toFixed 5, lt_hN, lt_iT toFixed 5, lt_iN, lt_fT toFixed 5, lt_fN, _m0 select 2, _m1 select 2, count allUnits, serverTime toFixed 1];
};

// the bench (before the clients join): per-call costs timed over many calls, so diag_tickTime's
// float32 steps do not matter. Batches of 5, 50, 500 records as the clients make them (w=9999).
lt_fnc_batch = {
    params ["_n"];
    private _b = [];
    for "_i" from 0 to _n - 1 do { _b pushBack [serverTime toFixed 3, 99, _i, 9999, format ["hc99_u%1", _i mod 10], "arifle_MX_F", "B_65x39_Caseless", [1234.56 + _i, 2345.67, 12.34]]; };
    _b
};
// The worker thread is drained (stats, untimed) after each variant, so its allocations do not
// overlap the next variant's calls.
lt_fnc_drain = { lt_ext callExtension ["stats", [9999]]; };
{
    private _n = _x;
    private _b = [_n] call lt_fnc_batch;
    private _s = str _b;
    private _k = 200;
    private _res = [];
    {
        private _code = _x;
        call lt_fnc_drain;
        isNil {   // unscheduled, so the scheduler does not suspend the loop
            private _t0 = diag_tickTime;
            for "_i" from 1 to _k do { call _code; };
            _res pushBack round ((diag_tickTime - _t0) / _k * 1e6);
        };
    } forEach [
        { private _y = str _b; },
        { lt_ext callExtension ["ingest", [_s]]; },
        { lt_ext callExtension ["ingest", [str _b]]; },
        { lt_ext callExtension ["ingest", [_b]]; },
        { lt_ext callExtension ["ingest", [_s]]; },
        { lt_ext callExtension ["ingest", [str _b]]; },
        { lt_ext callExtension ["ingest", [_b]]; }
    ];
    call lt_fnc_drain;
    diag_log text format ["[hotwashlt] bench records=%1 bytes=%2 str_us=%3 p2_us=%4 p2s_us=%5 p2a_us=%6 (second pass %7 %8 %9)", _n, count _s, _res select 0, _res select 1, _res select 2, _res select 3, _res select 4, _res select 5, _res select 6];
} forEach [5, 50, 500];
isNil {
    private _k = 20000;
    lt_w = 9999;
    private _args = [objNull, "arifle_MX_F", "arifle_MX_F", "Single", "B_65x39_Caseless", "30Rnd_65x39_caseless_mag", objNull, objNull];
    private _t0 = diag_tickTime;
    for "_i" from 1 to _k do { _args call lt_fnc_fired; };
    diag_log text format ["[hotwashlt] bench handler_us=%1 (FiredMan body, %2 calls)", ((diag_tickTime - _t0) / _k * 1e6) toFixed 2, _k];
    lt_buf = []; lt_w = 0; lt_hT = 0; lt_hN = 0; lt_seq = 0;
};
call lt_fnc_drain;

diag_log text format ["[hotwashlt] waiting for hcs %1", lt_hcs];
private _t0 = time;
waitUntil { sleep 1; count lt_ready >= lt_hcs || { time > _t0 + 600 } };
if (count lt_ready < lt_hcs) exitWith { diag_log text format ["[hotwashlt] error only %1 of %2 hcs", count lt_ready, lt_hcs]; diag_log text "[hotwashlt] all done"; };
diag_log text format ["[hotwashlt] hcs %1 config on=%2 off=%3 paths=%4 rates=%5", lt_ready, lt_onS, lt_offS, lt_paths, lt_rates];
sleep 10;

private _w = 0;
{
    private _path = _x;
    {
        private _rate = _x;
        _w = _w + 1;
        if (_path isEqualTo "p1") then {
            lt_watched = 0;
            { [_rate, _forEachIndex] remoteExecCall ["lt_fnc_spawn", _x]; } forEach lt_ready;
            private _t1 = time;
            waitUntil { sleep 1; lt_watched >= count lt_ready || { time > _t1 + 120 } };
            diag_log text format ["[hotwashlt] shooters w=%1 ready %2 of %3 units=%4", _w, lt_watched, count lt_ready, count allUnits];
        };
        sleep lt_settle;
        lt_w = _w;
        private _m = call lt_fnc_reset;
        [_w, _path, _rate, true] remoteExecCall ["lt_fnc_phase", lt_ready];
        sleep lt_onS;
        [_w, _path, _rate, "on", _m] call lt_fnc_win;
        [_w, _path, _rate, false] remoteExecCall ["lt_fnc_phase", lt_ready];
        _m = call lt_fnc_reset;
        sleep lt_offS;
        [_w, _path, _rate, "off", _m] call lt_fnc_win;
        lt_w = 0;
        if (_path isEqualTo "p1") then { [] remoteExecCall ["lt_fnc_despawn", lt_ready]; sleep 5; };
        diag_log text format ["[hotwashlt] recv path=%1 rate=%2 %3", _path, _rate, (lt_ext callExtension ["stats", [_w]]) select 0];
    } forEach lt_rates;
} forEach lt_paths;
diag_log text format ["[hotwashlt] recv path=none rate=0 %1", (lt_ext callExtension ["stats", [0]]) select 0];
diag_log text "[hotwashlt] all done";
