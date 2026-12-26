// Throwaway: the load test on a headless client. Paths 2 and 3: synthetic shot records at the
// window's rate, pushed once a second; path 1: AI shooters local to this client fire at the ground.
lt_me = clientOwner;
lt_active = false; lt_cw = 0; lt_cpath = ""; lt_crate = 0; lt_buf = []; lt_shooters = []; lt_fired = 0;
lt_names = []; for "_i" from 0 to 9 do { lt_names pushBack format ["hc%1_u%2", lt_me, _i]; };
lt_pos = []; for "_i" from 0 to 9 do { lt_pos pushBack [1234.56 + _i * 11.11, 2345.67 + _i * 7.77, 12.34 + _i * 0.31]; };
lt_conn = (lt_ext callExtension ["connect", [format ["127.0.0.1:%1", lt_port]]]) select 0;

lt_fnc_flush = {
    if (lt_buf isEqualTo []) exitWith {};
    private _t0 = diag_tickTime;
    private _b = lt_buf; lt_buf = [];
    switch (lt_cpath) do {
        case "p2": { [str _b] remoteExecCall ["lt_fnc_ingest", 2]; };
        case "p2s": { [_b] remoteExecCall ["lt_fnc_ingestS", 2]; };
        case "p2a": { [_b] remoteExecCall ["lt_fnc_ingestA", 2]; };
        case "p3": { lt_ext callExtension ["send", [str _b]]; };
    };
    private _dt = diag_tickTime - _t0;
    lt_sendT = lt_sendT + _dt; lt_sendN = lt_sendN + 1; lt_sendMax = lt_sendMax max _dt;
};

lt_fnc_phase = {
    params ["_w", "_path", "_rate", "_on"];
    if (_on) then {
        lt_cw = _w; lt_cpath = _path; lt_crate = _rate; lt_gen = 0; lt_seq = 0; lt_buf = []; lt_fired = 0; lt_rr = 0;
        lt_sendT = 0; lt_sendN = 0; lt_sendMax = 0; lt_maxDt = 0;
        lt_t0 = diag_tickTime; lt_next = lt_t0 + 1; lt_f0 = diag_frameNo;
        if (_path isEqualTo "p3") then { (lt_ext callExtension ["sendstats", []]) select 0; };
        lt_active = true;
    } else {
        lt_active = false;
        if !(_path isEqualTo "p1") then { call lt_fnc_flush; };
        lt_dur = diag_tickTime - lt_t0; lt_frames = diag_frameNo - lt_f0;
        [] spawn {
            sleep 3;
            private _rs = if (lt_cpath isEqualTo "p3") then { (lt_ext callExtension ["sendstats", []]) select 0 } else { "" };
            [format ["[hotwashlt] sent w=%1 path=%2 rate=%3 src=%4 gen=%5 fired=%6 dur=%7 sendN=%8 sendT=%9 sendMax=%10 frames=%11 maxdt=%12 rs=%13 conn=%14",
                lt_cw, lt_cpath, lt_crate, lt_me, lt_gen, lt_fired, lt_dur toFixed 3, lt_sendN, lt_sendT toFixed 5, lt_sendMax toFixed 5,
                lt_frames, lt_maxDt toFixed 4, _rs, lt_conn]] remoteExecCall ["lt_fnc_log", 2];
        };
    };
};

lt_fnc_spawn = {
    params ["_rate", "_idx"];
    private _n = ceil (_rate / lt_perShooter);
    lt_shooters = [];
    private _g = grpNull;
    for "_i" from 0 to _n - 1 do {
        if (_i mod 10 == 0) then { _g = createGroup [west, true]; _g setBehaviour "COMBAT"; _g setCombatMode "BLUE"; };
        private _pos = [1000 + _idx * 400 + (_i mod 25) * 4, 1000 + floor (_i / 25) * 40, 0];
        private _u = _g createUnit ["B_Soldier_F", _pos, [], 0, "CAN_COLLIDE"];
        removeAllWeapons _u;
        _u addMagazine "200Rnd_65x39_cased_Box";
        _u addWeapon "LMG_Mk200_F";
        _u selectWeapon "LMG_Mk200_F";
        { _u disableAI _x; } forEach ["MOVE", "PATH", "AUTOTARGET", "TARGET", "AUTOCOMBAT"];
        _u setDir 0;
        _u doWatch (_pos vectorAdd [0, 12, 0]);
        _u addEventHandler ["Fired", { params ["_u", "_wp"]; lt_fired = lt_fired + 1; if (_u ammo _wp < 20) then { _u setAmmo [_wp, 200]; }; }];
        lt_shooters pushBack _u;
    };
    [lt_shooters, lt_me] spawn { sleep 5; _this remoteExecCall ["lt_fnc_watch", 2]; };
};
lt_fnc_despawn = {
    private _gs = [];
    { _gs pushBackUnique group _x; deleteVehicle _x; } forEach lt_shooters;
    lt_shooters = [];
    { deleteGroup _x; } forEach _gs;
};

addMissionEventHandler ["EachFrame", {
    if (!lt_active) exitWith {};
    if (diag_deltaTime > lt_maxDt) then { lt_maxDt = diag_deltaTime; };
    private _now = diag_tickTime;
    private _due = floor ((_now - lt_t0) * lt_crate) - lt_gen;
    if (_due <= 0) exitWith {};
    if (lt_cpath isEqualTo "p1") then {
        private _n = count lt_shooters;
        if (_n == 0) exitWith {};
        _due = _due min _n;   // at most one shot per shooter per frame
        for "_i" from 1 to _due do {
            (lt_shooters select (lt_rr mod _n)) forceWeaponFire ["LMG_Mk200_F", "manual"];
            lt_rr = lt_rr + 1;
        };
        lt_gen = lt_gen + _due;
    } else {
        private _t = serverTime toFixed 3;
        for "_i" from 1 to _due do {
            lt_buf pushBack [_t, lt_me, lt_seq, lt_cw, lt_names select (lt_seq mod 10), "arifle_MX_F", "B_65x39_Caseless", lt_pos select (lt_seq mod 10)];
            lt_seq = lt_seq + 1;
        };
        lt_gen = lt_gen + _due;
        if (_now >= lt_next) then { call lt_fnc_flush; lt_next = lt_next + 1; };
    };
}];

sleep 2;
[lt_me] remoteExecCall ["lt_fnc_ready", 2];
diag_log text format ["[hotwashlt] client %1 ready, connect %2", lt_me, lt_conn];
