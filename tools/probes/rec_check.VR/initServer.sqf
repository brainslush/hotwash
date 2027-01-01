// The recorder's check (tools/probes/rec_check.sh), .
// CBA's mission settings (cba_settings.sqf) turn the addon's recorder on with no players needed,
// so it starts by itself; config.sqf (fn_preInit.sqf reads it) sets ap_n, ap_mode, ap_recMin.
// Every result is an "[ap] <time> ..." line in the RPT.
//
// ap_mode "rec": ap_n men (half west, half east, groups of 6, skill low so fights last) patrol a
// 600 m box round (4096, 4096) on cycling waypoints; dead men are deleted after 30 s and a side
// below ap_n / 2 - 6 alive gets a new group. ap_recMin minutes are recorded, one "recwin" line a
// minute (frames, worst frame, the recorder's own ms from hotwash_cost). In minute ap_recLeanAt a
// lone man kneeling far off is switched into "AadjPknlMstpSrasWrflDleft" with a mark ("lean",
// his recorder number); an MRAP with three crew drives a loop. Then hotwash_fnc_stop, and the run's
// folder in a "rec stopped" line.
// Beside the fight, the scripted cases of the core records (ap_cases, recorder milestone 1), each with
// a mark: a man joins another group ("join"), that group's leader dies ("leaderdeath"), a man is
// made captive ("captive", a side row), a marker with the text ap_mtext is made, moved and deleted
// and a polyline made ("marker"), then three headless-client sessions (the check script starts
// and stops the client on the "hc want start|stop" lines): the first as the recorder has it (a
// headless client is no player: no rows), the second and third with hotwash_playerTestHC set to a
// man ("hcstand"), so a headless client stands in for a player (take and leave rows). With
// ap_player (PLAYER=1) the mission then waits up to 30 min for a person to join, leave and
// rejoin. The stop waits for the cases.
// ap_mode "ace" (with @ace, ap_preset basic or advanced in cba_settings.sqf): the ACE plugin's
// cases (ap_phaseAce, recorder milestone 1) with one headless client, each with a mark of its shooter
// s and victim v: "acekill" a headless-client man shoots a server man dead (lethal ACE damage
// with the shooter as instigator if he is only unconscious after 60 s); "aceuncon" a server man
// shoots a headless-client man (one round at a time until he is wounded), who is then made
// unconscious if the round did not, and woken by a full heal; "acekillhc" the same man killed
// with lethal ACE damage, the server man as instigator; "acereopen" a server man wounded through
// ACE, his leg's wounds bandaged and reopened by script as ACE does them (amounts moved to
// ace_medical_bandagedWounds and back, bandaged first): no new wound rows. Then hotwash_fnc_stop.
// ap_mode "acecost" (with @ace): ap_n men fight for ap_recMin minutes, no cases, no headless
// client; per minute the core's recwin line and an "acecost" line (the plugin's poll time from
// hotwash_ace_cost). Then hotwash_fnc_stop.
// ap_mode "load" (check 2 of design 7.3, recorder milestone 1; cba_settings.sqf has hotwash_enabled off,
// so the mission starts the run itself): ap_n men fight as in "rec" (an MRAP loop beside), every
// ap_hcShare-th group made moved to the headless client (0: none), ap_warm s to get the fight
// going, then minute windows: ap_off off (no recorder), ap_recMin on (hotwash_fnc_start ...
// hotwash_fnc_stop), ap_off off again, each a "loadwin" line (as recwin, with the mode, the shots
// and the men on the server and remote). With ap_bench, before the stop, "bench" lines: the
// tick's pieces timed alone over many calls (ms per call).
// ap_mode "mchange": the mission played twice in one server process, "#restart" between the
// plays (ap_phaseMchange below).
ap_log = { diag_log text format ["[ap] %1 %2", round (time * 100) / 100, (_this apply { if (_x isEqualType "") then { _x } else { str _x } }) joinString " "]; };
ap_c = [4096, 4096, 0];
["start", "mode", ap_mode, "n", ap_n, "recMin", ap_recMin, "hotwash", !isNil "hotwash_fnc_start",
    "enabled", missionNamespace getVariable ["hotwash_enabled", "nil"], "minPlayers", missionNamespace getVariable ["hotwash_minPlayers", "nil"]] call ap_log;

ap_groups = [];
ap_dead = [];
ap_kinds = [
    [west, ["B_Soldier_TL_F", "B_soldier_AR_F", "B_Soldier_F", "B_soldier_LAT_F", "B_Soldier_GL_F", "B_medic_F"]],
    [east, ["O_Soldier_TL_F", "O_Soldier_AR_F", "O_Soldier_F", "O_Soldier_LAT_F", "O_Soldier_GL_F", "O_medic_F"]]
];
ap_spawn = {
    params ["_k"];
    (ap_kinds select _k) params ["_side", "_types"];
    private _pos = ap_c vectorAdd [random 600 - 300, [-350, 350] select _k, 0];
    private _g = createGroup [_side, true];
    {
        private _u = _g createUnit [_x, _pos, [], 5, "NONE"];
        _u setVariable ["ap_fight", true, true];
        // The mission's own shot count, on or off (load: windows compared at the same fight).
        _u addEventHandler ["FiredMan", { ap_firedN = ap_firedN + 1 }];
        _u setSkill 0.3;
        _u setSkill ["aimingAccuracy", 0.08];
    } forEach _types;
    _g setBehaviour "AWARE";
    _g setCombatMode "RED";
    _g setSpeedMode "NORMAL";
    for "_i" from 1 to 4 do {
        (_g addWaypoint [ap_c vectorAdd [random 600 - 300, random 600 - 300, 0], 0]) setWaypointType "MOVE";
    };
    (_g addWaypoint [ap_c, 0]) setWaypointType "CYCLE";
    ap_groups pushBack _g;
    // load: every ap_hcShare-th group to the headless client.
    ap_spawnN = ap_spawnN + 1;
    if (ap_hcId > 2 && { ap_hcShare > 0 } && { ap_spawnN % ap_hcShare == 0 }) then { [_g, ap_hcId] spawn ap_toHC };
    _g
};
ap_spawnN = 0;
ap_hcId = -1;
ap_firedN = 0;
ap_alive = { allUnits select { alive _x && { _x getVariable ["ap_fight", false] } } };
addMissionEventHandler ["EntityKilled", {
    params ["_u"];
    if (_u getVariable ["ap_fight", false]) then { ap_dead pushBack [time, _u] };
}];
ap_keepUp = {
    while { ap_fight } do {
        { _x params ["_t", "_u"]; if (time - _t > 30) then { deleteVehicle _u } } forEach ap_dead;
        ap_dead = ap_dead select { time - (_x select 0) <= 30 };
        ap_groups = ap_groups select { !isNull _x && { (units _x) findIf { alive _x } >= 0 } };
        {
            private _side = (ap_kinds select _x) select 0;
            if (({ side group _x == _side } count (call ap_alive)) < ap_n / 2 - 6) then { [_x] call ap_spawn };
        } forEach [0, 1];
        sleep 5;
    };
};

ap_lastTk = diag_tickTime;
ap_maxDt = 0;
addMissionEventHandler ["EachFrame", {
    private _tk = diag_tickTime;
    ap_maxDt = ap_maxDt max (_tk - ap_lastTk);
    ap_lastTk = _tk;
}];
ap_recWin = {
    params ["_i"];
    private _c0 = +(missionNamespace getVariable ["hotwash_cost", [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]]);
    private _f0 = diag_frameNo;
    private _w0 = diag_tickTime;
    ap_maxDt = 0;
    sleep 60;
    private _c1 = +(missionNamespace getVariable ["hotwash_cost", [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]]);
    private _ms = { round (((_c1 select _this) - (_c0 select _this)) * 100000) / 100 };
    ["recwin", _i, "frames", diag_frameNo - _f0, "wall", round ((diag_tickTime - _w0) * 1000) / 1000,
        "maxdt_ms", round (ap_maxDt * 10000) / 10,
        "rec_ms", round (((_c1 select 1) - (_c0 select 1) + (_c1 select 3) - (_c0 select 3)) * 100000) / 100,
        "tick_ms", 1 call _ms, "eh_ms", 3 call _ms, "ticks", (_c1 select 0) - (_c0 select 0),
        "longest_ms", round ((_c1 select 2) * 10000) / 10, "pushes", (_c1 select 4) - (_c0 select 4), "full", (_c1 select 5) - (_c0 select 5),
        "roster_ms", 6 call _ms, "men_ms", 7 call _ms, "vehs_ms", 8 call _ms, "polls_ms", 9 call _ms, "push_ms", 10 call _ms,
        "alive", count (call ap_alive), "fps", round (diag_fps * 10) / 10] call ap_log;
};

// Connections as the mission sees them (the recorder has its own handler).
ap_hcConn = 0; ap_hcDisc = 0; ap_plConn = 0; ap_plDisc = 0;
addMissionEventHandler ["PlayerConnected", {
    params ["_id", "_uid", "_name", "_jip", "_owner"];
    if (_owner == 2) exitWith {};
    if ((_uid select [0, 2]) == "HC") then { ap_hcConn = ap_hcConn + 1 } else { ap_plConn = ap_plConn + 1 };
    ["connected", "hc", (_uid select [0, 2]) == "HC", "uid", _uid, "jip", _jip, "owner", _owner] call ap_log;
}];
addMissionEventHandler ["PlayerDisconnected", {
    params ["_id", "_uid", "_name", "_jip", "_owner"];
    if (_owner == 2) exitWith {};
    if ((_uid select [0, 2]) == "HC") then { ap_hcDisc = ap_hcDisc + 1 } else { ap_plDisc = ap_plDisc + 1 };
    ["disconnected", "hc", (_uid select [0, 2]) == "HC", "uid", _uid, "owner", _owner] call ap_log;
}];
ap_id = { (_this getVariable ["hotwash_u", ["", 0]]) select 1 };
ap_gid = { (_this getVariable ["hotwash_g", ["", 0]]) select 1 };
// Quotes, a comma, a newline, a non-ASCII letter: a,"b"<LF>ä
ap_mtext = "a,""b""" + toString [10] + "ä";
ap_hcSession = {
    params ["_k", "_stand"];
    hotwash_playerTestHC = _stand;
    if (!isNull _stand) then { ["hcstand", [["k", _k], ["u", _stand call ap_id]]] call hotwash_fnc_mark };
    private _c0 = ap_hcConn;
    private _d0 = ap_hcDisc;
    private _t0 = time;
    ["hc", "want", "start", _k] call ap_log;
    waitUntil { sleep 1; ap_hcConn > _c0 || { time - _t0 > 300 } };
    if (ap_hcConn == _c0) exitWith { ["hc", "session", _k, "no connection"] call ap_log; hotwash_playerTestHC = objNull };
    private _hc = { missionNamespace getVariable ["ap_hc", objNull] };
    waitUntil { sleep 1; (!isNull (call _hc) && { owner (call _hc) > 2 }) || { time - _t0 > 400 } };
    sleep 5;
    private _info = allUsers apply { getUserInfo _x } select { _x param [7, false] };
    ["hc", "session", _k, "in", "owner", owner (call _hc), "users", _info apply { [_x select 0, _x select 2, _x select 6, _x select 7, _x select 10] }] call ap_log;
    ["hc", "want", "stop", _k] call ap_log;
    waitUntil { sleep 1; ap_hcDisc > _d0 || { time - _t0 > 500 } };
    sleep 3;
    hotwash_playerTestHC = objNull;
    ["hc", "session", _k, "done", "disconnected", ap_hcDisc > _d0] call ap_log;
};
ap_cases = {
    private _p = [1500, 1000, 0];
    private _gA = createGroup [west, true];
    private _gB = createGroup [west, true];
    { _gA createUnit ["B_Soldier_F", _p vectorAdd [_x * 3, 0, 0], [], 0, "CAN_COLLIDE"] } forEach [0, 1];
    { _gB createUnit ["B_Soldier_F", _p vectorAdd [_x * 3, 20, 0], [], 0, "CAN_COLLIDE"] } forEach [0, 1, 2];
    { _x disableAI "PATH" } forEach (units _gA + units _gB);
    waitUntil { sleep 0.5; ((units _gA + units _gB) findIf { (_x call ap_id) == 0 }) < 0 };
    sleep 2;
    // A man (not the leader) joins group B.
    private _m = (units _gA) select 1;
    isNil {
        ["join", [["u", _m call ap_id], ["from", _gA call ap_gid], ["to", _gB call ap_gid]]] call hotwash_fnc_mark;
        [_m] join _gB;
    };
    ["case", "join", _m call ap_id, "from", _gA call ap_gid, "to", _gB call ap_gid] call ap_log;
    sleep 3;
    // B's leader dies.
    private _l = leader _gB;
    isNil {
        ["leaderdeath", [["u", _l call ap_id], ["g", _gB call ap_gid]]] call hotwash_fnc_mark;
        _l setDamage 1;
    };
    private _t0 = time;
    waitUntil { sleep 0.5; leader _gB != _l || { time - _t0 > 30 } };
    sleep 2;
    ["case", "leaderdeath", _l call ap_id, "g", _gB call ap_gid, "new leader", (leader _gB) call ap_id] call ap_log;
    // A vehicle of each side without a crew, and one that has its driver from the first moment.
    private _empty = ["B_MRAP_01_F", "O_MRAP_02_F", "I_MRAP_03_F", "C_Offroad_01_F"] apply {
        createVehicle [_x, _p vectorAdd [50, 50, 0], [], 30, "NONE"]
    };
    private _driven = objNull;
    isNil {
        _driven = createVehicle ["O_MRAP_02_F", _p vectorAdd [150, 50, 0], [], 30, "NONE"];
        ((createGroup [west, true]) createUnit ["B_Soldier_F", _p vectorAdd [150, 40, 0], [], 0, "NONE"]) moveInDriver _driven;
    };
    sleep 3;
    private _numbers = (_empty + [_driven]) apply { _x call ap_id };
    ["vehicles", [["w", _numbers select 0], ["e", _numbers select 1], ["i", _numbers select 2], ["c", _numbers select 3], ["d", _numbers select 4]]] call hotwash_fnc_mark;
    ["case", "vehicles", _numbers] call ap_log;
    // A's leader, alone now, made captive: his side is civ.
    private _c = leader _gA;
    isNil {
        ["captive", [["u", _c call ap_id]]] call hotwash_fnc_mark;
        _c setCaptive true;
    };
    sleep 3;
    ["case", "captive", _c call ap_id, "side", side _c] call ap_log;
    // A marker made, moved, deleted; a polyline.
    ["marker", [["name", "ap_m1"]]] call hotwash_fnc_mark;
    createMarker ["ap_m1", [1200, 1200]];
    "ap_m1" setMarkerType "mil_dot";
    "ap_m1" setMarkerColor "ColorRed";
    "ap_m1" setMarkerText ap_mtext;
    sleep 3;
    ["case", "marker", "text read back unchanged", (markerText "ap_m1") isEqualTo ap_mtext, "chars", count toArray markerText "ap_m1"] call ap_log;
    "ap_m1" setMarkerPos [1300, 1300];
    sleep 3;
    deleteMarker "ap_m1";
    createMarker ["ap_m2", [1100, 1100]];
    "ap_m2" setMarkerShape "POLYLINE";
    "ap_m2" setMarkerPolyline [1100, 1100, 1150, 1180, 1200, 1100];
    sleep 2;
    ["case", "polyline", markerShape "ap_m2", markerPolyline "ap_m2"] call ap_log;
    // Transparency and fill: hidden 3 frames after it is made; hidden, shown and filled otherwise
    // later; deleted in the next frame.
    // Many, over more than a second: some are made just before a push.
    for "_i" from 1 to 30 do {
        private _name = format ["ap_h1_%1", _i];
        createMarker [_name, [1000, 1200 + _i]];
        _name setMarkerShape "ELLIPSE";
        [{ _this setMarkerAlpha 0 }, _name, 3] call CBA_fnc_execAfterNFrames;
        sleep 0.05;
    };
    createMarker ["ap_h4", [1000, 1300]];
    "ap_h4" setMarkerShape "ELLIPSE";
    [{ deleteMarker "ap_h4" }, [], 1] call CBA_fnc_execAfterNFrames;
    createMarker ["ap_h3", [1000, 1100]];
    "ap_h3" setMarkerShape "RECTANGLE";
    sleep 3;
    "ap_h3" setMarkerAlpha 0;
    sleep 3;
    "ap_h3" setMarkerAlpha 1;
    sleep 3;
    "ap_h3" setMarkerBrush "Border";
    sleep 3;
    ["case", "hidden", "alphas", ["ap_h1_1", "ap_h2", "ap_h3"] apply { markerAlpha _x }, "brush", markerBrush "ap_h3"] call ap_log;
    // Headless-client sessions: as recorded (none), then standing in for a player twice, in
    // group B's men (the second a new unit, as a player rejoining into another slot).
    [1, objNull] call ap_hcSession;
    [2, (units _gB select { alive _x }) select 0] call ap_hcSession;
    [3, (units _gB select { alive _x }) select 1] call ap_hcSession;
    if (ap_player) then {
        ["player", "waiting", "join, leave, rejoin, then stay 10 s (30 min at most)"] call ap_log;
        private _t0 = time;
        waitUntil {
            sleep 1;
            (ap_plConn >= 2 && { ap_plDisc >= 1 } && { (allPlayers - entities "HeadlessClient_F") isNotEqualTo [] }) || { time - _t0 > 1800 }
        };
        sleep 10;
        ["player", "done", "connected", ap_plConn, "disconnected", ap_plDisc] call ap_log;
    };
    ap_casesDone = true;
};
ap_casesDone = false;

ap_phaseRec = {
    private _t0 = time;
    waitUntil { sleep 0.5; (missionNamespace getVariable ["hotwash_on", false]) || { time - _t0 > 60 } };
    if !(missionNamespace getVariable ["hotwash_on", false]) exitWith { ["rec", "not started"] call ap_log };
    ["rec", "started", hotwash_run, hotwash_path] call ap_log;
    for "_i" from 1 to (ap_n / 12) do { [0] call ap_spawn; [1] call ap_spawn };
    ap_fight = true;
    [] spawn ap_keepUp;
    // The lone man for the lean, kneeling far from the fight; his first samples come before it.
    private _lg = createGroup [west, true];
    private _lu = _lg createUnit ["B_Soldier_F", [1000, 1000, 0], [], 0, "CAN_COLLIDE"];
    _lu setDir 0;
    _lu setUnitPos "MIDDLE";
    _lu disableAI "PATH";
    ap_leanMan = _lu;
    // The MRAP's loop, its crew in their own group.
    private _vg = createGroup [west, true];
    private _veh = createVehicle ["B_MRAP_01_F", [2500, 2500, 0], [], 0, "NONE"];
    { (_vg createUnit ["B_Soldier_F", [2500, 2490, 0], [], 0, "NONE"]) moveInAny _veh } forEach [1, 2, 3];
    { (_vg addWaypoint [[2500, 2500, 0] vectorAdd _x, 0]) setWaypointType "MOVE" } forEach [[300, 0, 0], [300, 300, 0], [0, 300, 0]];
    (_vg addWaypoint [[2500, 2500, 0], 0]) setWaypointType "CYCLE";
    [] spawn ap_cases;
    for "_i" from 1 to ap_recMin do {
        if (_i == ap_recLeanAt) then {
            [] spawn {
                sleep 20;
                private _u = ap_leanMan;
                private _id = (_u getVariable ["hotwash_u", ["", 0]]) select 1;
                // One unscheduled block: the move and its mark at the same time.
                isNil {
                    _u switchMove "AadjPknlMstpSrasWrflDleft";
                    ["lean", [["u", _id], ["anim", "AadjPknlMstpSrasWrflDleft"]]] call hotwash_fnc_mark;
                };
                ["rec", "lean", _id, "at", time, "anim", animationState _u] call ap_log;
            };
        };
        [_i] call ap_recWin;
    };
    private _t1 = time;
    waitUntil { sleep 1; ap_casesDone || { time - _t1 > 2400 } };
    ["rec", "cases", ["timed out", "done"] select ap_casesDone] call ap_log;
    private _cost = +hotwash_cost;
    private _status = ("hotwash" callExtension ["status", []]) select 0;
    private _out = "";
    isNil {
        // Made in the frame of the stop: written without having waited.
        createMarker ["ap_h5", [1000, 1400]];
        _out = ["stop"] call hotwash_fnc_stop;
    };
    ["rec", "status", _status] call ap_log;
    ["rec", "stopped", _out] call ap_log;
    ["rec", "cost", _cost] call ap_log;
    ap_fight = false;
};

// ---- ap_mode "ace"
// A group moved to the headless client, checked: retried until the group and its men are remote
// (setGroupOwner is slow and partial at first, capture probe).
ap_toHC = {
    params ["_g", "_hcId"];
    for "_try" from 1 to 15 do {
        _g setGroupOwner _hcId;
        sleep 1;
        if (groupOwner _g == _hcId && { ((units _g) findIf { local _x }) < 0 }) exitWith {};
    };
    groupOwner _g == _hcId && { ((units _g) findIf { local _x }) < 0 }
};
// One man in a group of his own; unarmed: no weapons, does not move, captive until his case.
ap_aceMan = {
    params ["_side", "_type", "_pos", ["_unarmed", false]];
    private _g = createGroup [_side, true];
    private _u = _g createUnit [_type, _pos, [], 0, "CAN_COLLIDE"];
    _u setSkill 1;
    if (_unarmed) then { removeAllWeapons _u; _u disableAI "PATH"; _u setCaptive true };
    _u
};
ap_engage = {
    params ["_s", "_v"];
    (group _s) setCombatMode "RED";
    (group _s) setBehaviour "COMBAT";
    _s reveal [_v, 4];
    _s doWatch _v;
    _s doTarget _v;
    _s doFire _v;
};
ap_waitDead = {
    params ["_v", "_s", "_window", "_case"];
    private _t0 = time;
    waitUntil { sleep 0.5; !alive _v || { time - _t0 > _window } };
    if (alive _v) then {
        ["case", _case, "alive after", _window, "s, uncon", _v getVariable ["ACE_isUnconscious", false], "lethal ACE damage"] call ap_log;
        [_v, 10, "head", "bullet", _s] remoteExec ["ace_medical_fnc_addDamageToUnit", _v];
        _t0 = time;
        waitUntil { sleep 0.5; !alive _v || { time - _t0 > 15 } };
    };
    if (alive _v) then { ["case", _case, "still alive, setDamage 1"] call ap_log; _v setDamage 1 };
    sleep 3;
};
ap_phaseAce = {
    private _t0 = time;
    waitUntil { sleep 0.5; (missionNamespace getVariable ["hotwash_on", false]) || { time - _t0 > 60 } };
    if !(missionNamespace getVariable ["hotwash_on", false]) exitWith { ["rec", "not started"] call ap_log };
    ["rec", "started", hotwash_run, hotwash_path, "ace", getText (configFile >> "CfgPatches" >> "ace_main" >> "versionStr"), "preset", ap_preset] call ap_log;
    private _d0 = ap_hcDisc;
    ["hc", "want", "start", 1] call ap_log;
    _t0 = time;
    waitUntil { sleep 1; (!isNil "ap_hc" && { !isNull ap_hc } && { owner ap_hc > 2 }) || { time - _t0 > 400 } };
    if (isNil "ap_hc" || { isNull ap_hc } || { owner ap_hc <= 2 }) exitWith { ["hc", "session", 1, "no connection"] call ap_log };
    private _hcId = owner ap_hc;
    ["hc", "session", 1, "in", "owner", _hcId] call ap_log;
    sleep 5;

    // acekill: the headless client's man shoots a server man dead. The shooter is moved first,
    // the victim made after, so nobody fires before the case.
    private _p = [2000, 2000, 0];
    private _s1 = [west, "B_Soldier_F", _p] call ap_aceMan;
    private _moved = [group _s1, _hcId] call ap_toHC;
    private _v1 = [east, "O_Soldier_F", _p vectorAdd [0, 40, 0], true] call ap_aceMan;
    sleep 2;
    ["acekill", [["s", [_s1] call hotwash_fnc_id], ["v", [_v1] call hotwash_fnc_id]]] call hotwash_fnc_mark;
    ["case", "acekill", "shooter moved", _moved, "local", local _s1, "victim local", local _v1] call ap_log;
    _v1 setCaptive false;
    [[_s1, _v1], ap_engage] remoteExec ["call", _s1];
    [_v1, _s1, 60, "acekill"] call ap_waitDead;
    ["case", "acekill", "done", "cause", _v1 getVariable ["ace_medical_causeOfDeath", "nil"]] call ap_log;
    deleteVehicle _s1;

    // aceuncon: a server man shoots a headless-client man, one round at a time, until he is wounded.
    _p = [4000, 2000, 0];
    private _v2 = [east, "O_Soldier_F", _p vectorAdd [0, 30, 0], true] call ap_aceMan;
    _moved = [group _v2, _hcId] call ap_toHC;
    private _s2 = [west, "B_Soldier_F", _p] call ap_aceMan;
    { _s2 removeMagazine _x } forEach magazines _s2;
    _s2 removeWeapon handgunWeapon _s2;
    _s2 setAmmo [primaryWeapon _s2, 1];
    sleep 2;
    ["aceuncon", [["s", [_s2] call hotwash_fnc_id], ["v", [_v2] call hotwash_fnc_id]]] call hotwash_fnc_mark;
    ["case", "aceuncon", "victim moved", _moved, "local", local _v2] call ap_log;
    [_v2, false] remoteExec ["setCaptive", _v2];
    private _hurt = { count (values (_v2 getVariable ["ace_medical_openWounds", createHashMap])) > 0 || { !alive _v2 } };
    for "_try" from 1 to 8 do {
        _s2 setAmmo [primaryWeapon _s2, 1];
        [_s2, _v2] call ap_engage;
        _t0 = time;
        waitUntil { sleep 0.5; (call _hurt) || { time - _t0 > 10 } };
        if (call _hurt) exitWith { ["case", "aceuncon", "wounded after", _try, "rounds"] call ap_log };
    };
    _s2 setAmmo [primaryWeapon _s2, 0];
    (group _s2) setCombatMode "BLUE";
    [_v2, true] remoteExec ["setCaptive", _v2];
    if (!alive _v2) then { ["case", "aceuncon", "victim died of the round"] call ap_log } else {
        sleep 2;
        if !(_v2 getVariable ["ACE_isUnconscious", false]) then { [_v2, true] call ace_medical_fnc_setUnconscious };
        _t0 = time;
        waitUntil { sleep 0.5; (_v2 getVariable ["ACE_isUnconscious", false]) || { time - _t0 > 10 } };
        ["case", "aceuncon", "uncon", _v2 getVariable ["ACE_isUnconscious", false]] call ap_log;
        sleep 6;
        [_v2] call ace_medical_fnc_fullHeal;
        _t0 = time;
        waitUntil { sleep 0.5; !(_v2 getVariable ["ACE_isUnconscious", false]) || { time - _t0 > 15 } };
        ["case", "aceuncon", "woken", !(_v2 getVariable ["ACE_isUnconscious", false])] call ap_log;
        sleep 3;
        // acekillhc: the same headless-client man killed through ACE, the server man as instigator.
        ["acekillhc", [["s", [_s2] call hotwash_fnc_id], ["v", [_v2] call hotwash_fnc_id]]] call hotwash_fnc_mark;
        [_v2, 10, "head", "bullet", _s2] remoteExec ["ace_medical_fnc_addDamageToUnit", _v2];
        [_v2, _s2, 15, "acekillhc"] call ap_waitDead;
        ["case", "acekillhc", "done", "cause", _v2 getVariable ["ace_medical_causeOfDeath", "nil"]] call ap_log;
    };

    // acereopen: a server man's wounds bandaged and reopened by script, the way ACE does it.
    private _r = [west, "B_Soldier_F", [6000, 2000, 0], true] call ap_aceMan;
    sleep 2;
    [_r, 0.4, "leftleg", "bullet", objNull] call ace_medical_fnc_addDamageToUnit;
    sleep 2;
    private _ow = _r getVariable ["ace_medical_openWounds", createHashMap];
    private _bw = _r getVariable ["ace_medical_bandagedWounds", createHashMap];
    private _leg = _ow getOrDefault ["leftleg", []];
    private _amounts = _leg apply { _x select 1 };
    _bw set ["leftleg", _leg apply { +_x }];
    { _x set [1, 0] } forEach _leg;
    _r setVariable ["ace_medical_bandagedWounds", _bw, true];
    _r setVariable ["ace_medical_openWounds", _ow, true];
    ["case", "acereopen", "bandaged", _amounts] call ap_log;
    sleep 2;
    ["acereopen", [["v", [_r] call hotwash_fnc_id]]] call hotwash_fnc_mark;
    // One unscheduled block with the plugin's read in it, so the reopened state is read for sure
    // (ACE's AI medic may bandage it again before the next poll).
    isNil {
        { _x set [1, 0] } forEach (_bw get "leftleg");
        { _x set [1, _amounts select _forEachIndex] } forEach _leg;
        _r setVariable ["ace_medical_bandagedWounds", _bw, true];
        _r setVariable ["ace_medical_openWounds", _ow, true];
        [_r] call hotwash_ace_fnc_wound;
    };
    ["case", "acereopen", "reopened at once", (_r getVariable ["ace_medical_openWounds", createHashMap]) getOrDefault ["leftleg", []]] call ap_log;
    sleep 1.2;
    ["case", "acereopen", "reopened after 1.2 s (the poll read it)", (_r getVariable ["ace_medical_openWounds", createHashMap]) getOrDefault ["leftleg", []]] call ap_log;
    sleep 2;
    ["case", "acereopen", "after 3.2 s", (_r getVariable ["ace_medical_openWounds", createHashMap]) getOrDefault ["leftleg", []]] call ap_log;
    [_hcId] call ap_treatCases;
    [_hcId] call ap_treatSpawn;

    ["hc", "want", "stop", 1] call ap_log;
    _t0 = time;
    waitUntil { sleep 1; ap_hcDisc > _d0 || { time - _t0 > 120 } };
    sleep 3;
    private _out = ["stop"] call hotwash_fnc_stop;
    ["rec", "stopped", _out] call ap_log;
};

// A man of the treatment cases: unarmed, and ACE's AI medic in him waits for ever (it treats nobody).
ap_treatMan = {
    params ["_type", "_pos"];
    private _u = [west, _type, _pos, true] call ap_aceMan;
    _u setVariable ["ace_medical_ai_currentTreatment", [1e10, objNull, "#wait", [], ""], true];
    _u
};
// Medic _m treats _p as ACE's menu does once its bar is full.
ap_treat = {
    params ["_m", "_p", "_fnc", ["_part", "leftleg"], ["_class", ""], ["_item", ""]];
    [_m, _p, _part, _class, _m, _item, false] call (missionNamespace getVariable ("ace_medical_treatment_fnc_" + _fnc));
};
ap_wound = { [_this, 0.4, "leftleg", "bullet", objNull] remoteExec ["ace_medical_fnc_addDamageToUnit", _this] };
// Every kind of treatment once, 3 s apart. What the menu's own conditions ask for (a broken leg, a
// bandaged wound, a heart that stands still) is set by hand.
ap_treatAll = {
    params ["_m", "_p"];
    _p call ap_wound;
    sleep 3;
    [_m, _p, "bandage", "leftleg", "FieldDressing", "ACE_fieldDressing"] call ap_treat;
    sleep 3;
    [_m, _p, "tourniquet", "leftleg", "ApplyTourniquet", "ACE_tourniquet"] call ap_treat;
    sleep 3;
    [_m, _p, "tourniquetRemove"] call ap_treat;
    _p setVariable ["ace_medical_fractures", [0, 0, 0, 0, 1, 0], true];
    sleep 3;
    [_m, _p, "splint", "leftleg", "Splint", "ACE_splint"] call ap_treat;
    sleep 3;
    [_m, _p, "medication", "leftarm", "Morphine", "ACE_morphine"] call ap_treat;
    sleep 3;
    [_m, _p, "ivBag", "leftarm", "SalineIV_250", "ACE_salineIV_250"] call ap_treat;
    _p setVariable ["ace_medical_bandagedWounds", createHashMapFromArray [["leftleg", [[20, 1, 0, 0.3]]]], true];
    sleep 3;
    [_p, "leftleg"] call ace_medical_treatment_fnc_stitchWound;
    _p setVariable ["ace_medical_inCardiacArrest", true, true];
    sleep 3;
    [_m, _p, "cprSuccess"] call ap_treat;
    sleep 3;
    _p setVariable ["ace_medical_inCardiacArrest", false, true];
    [_m, _p, "tourniquet", "leftleg", "ApplyTourniquet", "ACE_tourniquet"] call ap_treat;
    sleep 3;
    [_m, _p, "fullHeal"] call ap_treat;
    sleep 22;
};
// The soldier of the playable slot (the only AI that respawns) is treated, dies, comes back and is
// treated again: the server's man, then the headless client's.
ap_treatSpawn = {
    params ["_hcId"];
    private _id = { [_this] call hotwash_fnc_id };
    ap_back = objNull;
    addMissionEventHandler ["EntityRespawned", { ap_back = _this select 0 }];
    private _p = playableUnits param [0, objNull];
    ["case", "treatspawn", "playable", count playableUnits, "local", local _p] call ap_log;
    if (isNull _p) exitWith {};
    removeAllWeapons _p;
    private _at = [8000, 8000, 0];
    private _m = ["B_medic_F", _at] call ap_treatMan;
    private _once = {
        _p setVariable ["ace_medical_ai_currentTreatment", [1e10, objNull, "#wait", [], ""], true];
        _p setPosATL (_at vectorAdd [2, 0, 0]);
        sleep 2;
        _p call ap_wound;
        sleep 3;
        [_m, _p, "bandage", "leftleg", "FieldDressing", "ACE_fieldDressing"] call ap_treat;
        sleep 1.5;
        [_m, _p, "tourniquet", "leftleg", "ApplyTourniquet", "ACE_tourniquet"] call ap_treat;
        sleep 3;
    };
    {
        _x params ["_case", "_toHC"];
        if (_toHC) then { ["case", _case, "moved", [group _p, _hcId] call ap_toHC] call ap_log };
        // The second time he still has what he got as the first case's new man.
        if (!_toHC) then { call _once };
        private _old = _p;
        ap_back = objNull;
        _p setDamage 1;
        private _t0 = time;
        waitUntil { !isNull ap_back || { time - _t0 > 40 } };
        ["case", _case, "came back after", time - _t0, "local", local ap_back] call ap_log;
        if (isNull ap_back) exitWith {};
        _p = ap_back;
        sleep 5;
        [_case, [["m", _m call _id], ["p", _old call _id], ["n", _p call _id]]] call hotwash_fnc_mark;
        call _once;
        if (_toHC) exitWith {};
        // One shot of the new man, who has the old one's handlers too.
        _p addMagazine "30Rnd_65x39_caseless_mag";
        _p addWeapon "arifle_MX_F";
        sleep 2;
        // It takes him a moment to get the rifle up.
        for "_i" from 1 to 15 do {
            if (_p ammo "arifle_MX_F" < 30) exitWith {};
            _p forceWeaponFire ["arifle_MX_F", "Single"];
            sleep 1;
        };
        ["case", _case, "rounds left", _p ammo "arifle_MX_F"] call ap_log;
        removeAllWeapons _p;
    } forEach [["treatspawn", false], ["treatspawnhc", true]];
};
ap_treatCases = {
    params ["_hcId"];
    private _id = { [_this] call hotwash_fnc_id };
    private _ok = {
        params ["_name", "_got", "_want"];
        ["case", "lognew", _name, ["FAIL", "PASS"] select (_got isEqualTo _want), _got] call ap_log;
    };
    private _a = [1, 1, 1, 1, 1, 1, 1, 1];
    ["same", [_a, +_a] call hotwash_ace_fnc_logNew, []] call _ok;
    ["one more", [[1], [1, 1]] call hotwash_ace_fnc_logNew, [1]] call _ok;
    ["first", [[], [1, 2]] call hotwash_ace_fnc_logNew, [1, 2]] call _ok;
    ["shifted", [[1, 2, 3, 4, 5, 6, 7, 8], [4, 5, 6, 7, 8, 9, 9, 9]] call hotwash_ace_fnc_logNew, [9, 9, 9]] call _ok;

    private _at = [8000, 2000, 0];
    private _m = ["B_medic_F", _at] call ap_treatMan;
    private _p = ["B_Soldier_F", _at vectorAdd [2, 0, 0]] call ap_treatMan;
    sleep 2;
    ["treatall", [["m", _m call _id], ["p", _p call _id]]] call hotwash_fnc_mark;
    [_m, _p] call ap_treatAll;

    _at = [8000, 3000, 0];
    _m = ["B_medic_F", _at] call ap_treatMan;
    _p = ["B_Soldier_F", _at vectorAdd [2, 0, 0]] call ap_treatMan;
    private _moved = [group _p, _hcId] call ap_toHC;
    ["case", "treathc", "patient moved", _moved] call ap_log;
    ["treathc", [["m", _m call _id], ["p", _p call _id]]] call hotwash_fnc_mark;
    [_m, _p] call ap_treatAll;

    // Four bandages in a row.
    _at = [8000, 4000, 0];
    _m = ["B_medic_F", _at] call ap_treatMan;
    _p = ["B_Soldier_F", _at vectorAdd [2, 0, 0]] call ap_treatMan;
    ["treatrow", [["m", _m call _id], ["p", _p call _id]]] call hotwash_fnc_mark;
    _p call ap_wound; _p call ap_wound;
    sleep 2;
    for "_i" from 1 to 4 do {
        [_m, _p, "bandage", "leftleg", "FieldDressing", "ACE_fieldDressing"] call ap_treat;
        sleep 1.2;
    };

    // Two men of one name (ACE names a man again shortly after he is made).
    _at = [8000, 5000, 0];
    _m = ["B_medic_F", _at] call ap_treatMan;
    private _twin = ["B_medic_F", _at vectorAdd [0, 3, 0]] call ap_treatMan;
    _p = ["B_Soldier_F", _at vectorAdd [2, 0, 0]] call ap_treatMan;
    sleep 2;
    { _x setVariable ["ACE_NameRaw", "Twin", true] } forEach [_m, _twin];
    ["treattwins", [["p", _p call _id]]] call hotwash_fnc_mark;
    _p call ap_wound;
    sleep 2;
    [_m, _p, "bandage", "leftleg", "FieldDressing", "ACE_fieldDressing"] call ap_treat;
    sleep 2;

    // ACE's own AI medic; the wounded man himself waits, or he would treat himself.
    _at = [8000, 6000, 0];
    _m = [west, "B_medic_F", _at] call ap_aceMan;
    _p = ["B_Soldier_F", _at vectorAdd [3, 0, 0]] call ap_treatMan;
    [_p] joinSilent group _m;
    ["treatai", [["m", _m call _id], ["p", _p call _id]]] call hotwash_fnc_mark;
    _p call ap_wound;
    private _t0 = time;
    waitUntil { sleep 1; (_p getVariable ["ace_medical_log_activity", []]) isNotEqualTo [] || { time - _t0 > 90 } };
    ["case", "treatai", "treated after", time - _t0] call ap_log;
    sleep 3;

    // Treated before a recording: what fnc_start does at its end, for a man treated just now.
    _at = [8000, 7000, 0];
    _m = ["B_medic_F", _at] call ap_treatMan;
    _p = ["B_Soldier_F", _at vectorAdd [2, 0, 0]] call ap_treatMan;
    ["treatold", [["p", _p call _id]]] call hotwash_fnc_mark;
    isNil {
        [_m, _p, "medication", "leftarm", "Morphine", "ACE_morphine"] call ap_treat;
        [hotwash_ace_pfh] call CBA_fnc_removePerFrameHandler;
        [hotwash_ace_run] call hotwash_ace_fnc_watch;
    };
    sleep 3;
};

ap_phaseAceCost = {
    private _t0 = time;
    waitUntil { sleep 0.5; (missionNamespace getVariable ["hotwash_on", false]) || { time - _t0 > 60 } };
    if !(missionNamespace getVariable ["hotwash_on", false]) exitWith { ["rec", "not started"] call ap_log };
    ["rec", "started", hotwash_run, hotwash_path, "acecost", ap_n, "preset", ap_preset] call ap_log;
    for "_i" from 1 to (ap_n / 12) do { [0] call ap_spawn; [1] call ap_spawn };
    ap_fight = true;
    [] spawn ap_keepUp;
    for "_i" from 1 to ap_recMin do {
        private _a0 = +(missionNamespace getVariable ["hotwash_ace_cost", [0, 0, 0, 0]]);
        [_i] call ap_recWin;
        private _a1 = +(missionNamespace getVariable ["hotwash_ace_cost", [0, 0, 0, 0]]);
        ["acecost", _i, "polls", (_a1 select 0) - (_a0 select 0),
            "poll_ms", round (((_a1 select 1) - (_a0 select 1)) * 100000) / 100,
            "care_ms", round (((_a1 select 3) - (_a0 select 3)) * 100000) / 100,
            "longest_ms", round ((_a1 select 2) * 100000) / 100,
            "men", count allUnits, "watched", count flatten (missionNamespace getVariable ["hotwash_ace_watch", []])] call ap_log;
    };
    private _out = ["stop"] call hotwash_fnc_stop;
    ["rec", "stopped", _out] call ap_log;
    ap_fight = false;
};

// ---- ap_mode "mchange" (review finding 1: several missions in one server session)
// The mission is played twice in one server process: the first play records ap_recMin minutes
// (auto start), then ap_mcmd ("#restart" or "#missions") through serverCommand (ap_cmdPw, the
// server.cfg's serverCommandPassword) without hotwash_fnc_stop (with ap_noEnd its Ended and MPEnded
// handlers removed first); the second play (uiNamespace, which outlives a
// mission, counts the plays) records ap_recMin minutes and stops. The extension's start in the
// second play ends the first run "abandoned" unless Ended or MPEnded ran its stop.
ap_phaseMchange = {
    private _play = (uiNamespace getVariable ["ap_mchangePlay", 0]) + 1;
    uiNamespace setVariable ["ap_mchangePlay", _play];
    private _t0 = time;
    waitUntil { sleep 0.5; (missionNamespace getVariable ["hotwash_on", false]) || { time - _t0 > 60 } };
    if !(missionNamespace getVariable ["hotwash_on", false]) exitWith { ["rec", "not started"] call ap_log };
    ["mchange", "play", _play, "run", hotwash_run, "path", hotwash_path, "t0", hotwash_t0] call ap_log;
    for "_i" from 1 to (ap_n / 12) do { [0] call ap_spawn; [1] call ap_spawn };
    ap_fight = true;
    [] spawn ap_keepUp;
    for "_i" from 1 to ap_recMin do { [_i] call ap_recWin };
    if (_play == 1) then {
        // ap_noEnd: the recorder's Ended and MPEnded handlers removed first, as a mission left
        // without them (the extension's start must end the run).
        if (ap_noEnd) then {
            { removeMissionEventHandler _x } forEach (hotwash_meh select { (_x select 0) in ["Ended", "MPEnded"] });
            ["mchange", "end handlers removed"] call ap_log;
        };
        private _ok = ap_cmdPw serverCommand ap_mcmd;
        ["mchange", "restart", "sent", ap_mcmd, _ok] call ap_log;
        // The mission ends here; a line after the wait means it did not.
        sleep 120;
        ["mchange", "restart", "did not happen"] call ap_log;
    } else {
        private _out = ["stop"] call hotwash_fnc_stop;
        ["rec", "stopped", _out] call ap_log;
    };
    ap_fight = false;
};

// ---- ap_mode "client" (client capture)
// The server and two headless clients at once, A with the mod and B without, own four shooters
// and four targets each, 70 m apart. Each owner counts its own men's FiredMan and Hit in the
// mission's code: what the run must hold for the server and A ("ccount" lines; ids are recorder
// numbers). The marks cfire and cend are well before the first and after the last shot, so the
// counts do not depend on a clock. Then a second run, then A is killed and the server has its men.
ap_clIds = createHashMapFromArray [["S", 2]];
ap_clHere = { params ["_m", "_mod"]; ap_clIds set [["B", "A"] select _mod, _m] };
ap_clDone = createHashMap;
ap_clReport = { params ["_key", "_fired", "_hit"]; ap_clDone set [_key, [_fired, _hit]] };
// No round but the ones ap_clFire hands out: the loaded magazine empty, no other.
ap_clEmpty = {
    { private _u = _x; { _u removeMagazine _x } forEach magazines _u; _u setAmmo [primaryWeapon _u, 0]; _u setCombatMode "BLUE" } forEach _this;
};
// On the owner: count, keep the targets alive (a hit still counts), stand still.
ap_clPrep = {
    params ["_shooters", "_targets"];
    _shooters call ap_clEmpty;
    {
        _x disableAI "PATH";
        _x setSkill 1;
        _x addEventHandler ["FiredMan", { if (local (_this select 0)) then { ap_clFired = ap_clFired + 1 } }];
    } forEach _shooters;
    {
        _x disableAI "PATH";
        _x allowDamage true;
        _x addEventHandler ["HandleDamage", { (_this select 2) min 0.4 }];
        _x addEventHandler ["Hit", { if (local (_this select 0)) then { ap_clHit = ap_clHit + 1 } }];
    } forEach _targets;
};
// On the owner, scheduled: fire for _s seconds, 5 s for the last bullets, then the counts.
ap_clFire = {
    params ["_key", "_shooters", "_targets", "_s", ["_charge", false]];
    ap_clFired = 0;
    ap_clHit = 0;
    { (group _x) setBehaviour "COMBAT"; (group _x) setCombatMode "RED"; _x setUnitPos "UP"; _x reveal [_targets select _forEachIndex, 4] } forEach _shooters;
    // A placed charge: its projectile lies there and never ends.
    if (_charge) then {
        private _u = _shooters select 0;
        _u addBackpack "B_Carryall_khk";
        _u addMagazine "DemoCharge_Remote_Mag";
        sleep 1;
        _u fire ["DemoChargeMuzzle", "DemoChargeMuzzle", "DemoCharge_Remote_Mag"];
        sleep 3;
    };
    private _t0 = diag_tickTime;
    while { diag_tickTime - _t0 < _s } do {
        {
            private _v = _targets select _forEachIndex;
            _v setDamage 0;
            if (primaryWeaponMagazine _x isEqualTo []) then { _x addPrimaryWeaponItem "30Rnd_65x39_caseless_mag" };
            _x setAmmo [primaryWeapon _x, 30];
            _x doWatch _v;
            _x doTarget _v;
            if (diag_tickTime - _t0 > 3) then { _x forceWeaponFire [currentMuzzle _x, "Single"] };
        } forEach _shooters;
        sleep 0.25;
    };
    { (group _x) setCombatMode "BLUE"; _x doWatch objNull } forEach _shooters;
    _shooters call ap_clEmpty;
    sleep 5;
    [_key, ap_clFired, ap_clHit] remoteExecCall ["ap_clReport", 2];
};
// One round of fire by the owners _who, between the marks, _s seconds; its "ccount" lines.
ap_clRound = {
    params ["_name", "_who", "_s", ["_charge", false]];
    ap_clDone = createHashMap;
    ["cfire", [["round", _name]]] call hotwash_fnc_mark;
    sleep 1;
    {
        (ap_clMen get _x) params ["_shooters", "_targets"];
        [_x, _shooters, _targets, _s, _charge] remoteExec ["ap_clFire", owner (_shooters select 0)];
    } forEach _who;
    private _t0 = time;
    waitUntil { sleep 0.5; count ap_clDone == count _who || { time - _t0 > _s + 60 } };
    sleep 5;
    ["cend", [["round", _name]]] call hotwash_fnc_mark;
    {
        (ap_clMen get _x) params ["_shooters", "_targets"];
        (ap_clDone getOrDefault [_x, [-1, -1]]) params ["_fired", "_hit"];
        ["ccount", _name, _x, "machine", owner (_shooters select 0), "fired", _fired, "hit", _hit,
            "shooters", (_shooters apply { _x call ap_id }) joinString ",", "targets", (_targets apply { _x call ap_id }) joinString ","] call ap_log;
    } forEach _who;
};
ap_clStop = {
    // Past the extension's 10 s wait for what a row names.
    sleep 12;
    ["cstatus", _this, ("hotwash" callExtension ["status", []]) select 0] call ap_log;
    private _out = ["stop"] call hotwash_fnc_stop;
    ["rec", "stopped", _out] call ap_log;
};
// A treatment as ACE's menu gives it, on the medic's machine: begun, and a second later ended by ACE's
// own code (_how "Success" or "Failure").
ap_clTreat = {
    params ["_m", "_p", "_part", "_class", "_item", ["_how", "Success"]];
    private _args = [_m, _p, _part, _class, _m, _item, false];
    ["ace_treatmentStarted", _args] call CBA_fnc_localEvent;
    [{ [_this select 0] call (missionNamespace getVariable ("ace_medical_treatment_fnc_treatment" + (_this select 1))) },
        [_args, _how], 1] call CBA_fnc_waitAndExecute;
};
// Medics of A (with the mod) and of B (without), patients of the server and of B; at last A is
// killed right after a treatment.
ap_clTreatCases = {
    private _man = {
        params ["_type", "_x0", "_key"];
        private _u = [_type, [4000 + _x0, 3000, 0]] call ap_treatMan;
        private _to = ap_clIds get _key;
        if (_to > 2) then { ["moved", [group _u, _to] call ap_toHC, "to", _to] call ap_log };
        _u
    };
    private _mA = ["B_medic_F", 0, "A"] call _man;
    private _mB = ["B_medic_F", 2, "B"] call _man;
    private _pS = ["B_Soldier_F", 4, "S"] call _man;
    private _pB = ["B_Soldier_F", 6, "B"] call _man;
    ["clt", [["mA", _mA call ap_id], ["mB", _mB call ap_id], ["pS", _pS call ap_id], ["pB", _pB call ap_id]]] call hotwash_fnc_mark;
    {
        private _p = _x;
        { [_p, 0.4, _x, "bullet", objNull] remoteExec ["ace_medical_fnc_addDamageToUnit", _p] } forEach ["leftleg", "rightleg"];
    } forEach [_pS, _pB];
    sleep 4;
    private _bandage = ["FieldDressing", "ACE_fieldDressing"];
    {
        _x params ["_m", "_args"];
        [_args, ap_clTreat] remoteExec ["call", _m];
        sleep 4;
    } forEach [
        [_mA, [_mA, _pS, "leftleg"] + _bandage],
        [_mB, [_mB, _pS, "rightleg"] + _bandage],
        [_mA, [_mA, _pB, "leftleg"] + _bandage],
        [_mB, [_mB, _pB, "rightleg"] + _bandage],
        [_mA, [_mA, _pS, "leftarm", "ApplyTourniquet", "ACE_tourniquet"]],
        [_mA, [_mA, _pS, "leftarm", "ApplyTourniquet", "ACE_tourniquet"]],
        [_mA, [_mA, _pS, "leftleg"] + _bandage + ["Failure"]]
    ];
    ["cltlast"] call hotwash_fnc_mark;
    [[_mA, _pS, "leftleg"] + _bandage, ap_clTreat] remoteExec ["call", _mA];
    private _t0 = time;
    waitUntil { (count (_pS getVariable ["ace_medical_log_activity", []])) > 3 || { time - _t0 > 10 } };
    private _d0 = ap_hcDisc;
    ["hc", "want", "killA"] call ap_log;
    _t0 = time;
    waitUntil { sleep 0.5; ap_hcDisc > _d0 || { time - _t0 > 120 } };
};
// With ACE=1: a man of the server, of A and of B each wounded through ACE by a server man, where he
// is local; then A's man goes to the server and the server's man to A, and each is wounded once
// more; then the server's (now A's) and B's man are killed. The marks bound the windows ("acewin" lines).
ap_phaseClientAce = {
    private _s = [west, "B_Soldier_F", [3000, 3000, 0], true] call ap_aceMan;
    private _men = createHashMap;
    {
        private _v = [east, "O_Soldier_F", [3000 + 50 * _forEachIndex, 3100, 0], true] call ap_aceMan;
        private _m = ap_clIds get _x;
        if (_m > 2) then { ["moved", [group _v, _m] call ap_toHC, "to", _m] call ap_log };
        _men set [_x, _v];
    } forEach ["S", "A", "B"];
    sleep 5;
    private _wound = {
        params ["_v", "_part", "_s"];
        [_v, 0.4, _part, "bullet", _s] remoteExec ["ace_medical_fnc_addDamageToUnit", _v];
    };
    { [_men get _x, "leftleg", _s] call _wound } forEach ["S", "A", "B"];
    ["acewin", "ids", "s", _s call ap_id, "S", (_men get "S") call ap_id, "A", (_men get "A") call ap_id, "B", (_men get "B") call ap_id] call ap_log;
    ["cw1"] call hotwash_fnc_mark;
    sleep 4;
    ["ch1"] call hotwash_fnc_mark;
    { (group (_men get (_x select 0))) setGroupOwner (_x select 1) } forEach [["A", 2], ["S", ap_clIds get "A"]];
    private _t0 = time;
    waitUntil { sleep 0.5; (owner (_men get "A") == 2 && { owner (_men get "S") == ap_clIds get "A" }) || { time - _t0 > 30 } };
    ["acewin", "owners", "A", owner (_men get "A"), "S", owner (_men get "S")] call ap_log;
    sleep 4;
    ["cw2"] call hotwash_fnc_mark;
    { [_men get _x, "leftarm", _s] call _wound } forEach ["S", "A"];
    sleep 4;
    ["ckd"] call hotwash_fnc_mark;
    { [_men get _x, 10, "head", "bullet", _s] remoteExec ["ace_medical_fnc_addDamageToUnit", _men get _x] } forEach ["S", "B"];
    sleep 6;
    ["cwend"] call hotwash_fnc_mark;
    call ap_clTreatCases;
    "ace" call ap_clStop;
    ["hc", "want", "stop", 1] call ap_log;
};
ap_phaseClient = {
    private _t0 = time;
    waitUntil { sleep 0.5; (missionNamespace getVariable ["hotwash_on", false]) || { time - _t0 > 60 } };
    if !(missionNamespace getVariable ["hotwash_on", false]) exitWith { ["rec", "not started"] call ap_log };
    { publicVariable _x } forEach ["ap_clEmpty", "ap_clPrep", "ap_clFire"];
    ["hc", "want", "start", 1] call ap_log;
    _t0 = time;
    waitUntil {
        sleep 2;
        { [clientOwner, isClass (configFile >> "CfgPatches" >> "hotwash_main")] remoteExecCall ["ap_clHere", 2] } remoteExecCall ["call", -2];
        count ap_clIds == 3 || { time - _t0 > 400 }
    };
    if (count ap_clIds < 3) exitWith { ["rec", "clients missing", ap_clIds] call ap_log };
    ["clients", "A", ap_clIds get "A", "B", ap_clIds get "B"] call ap_log;
    if (ap_preset != "") exitWith { call ap_phaseClientAce };
    ap_clMen = createHashMap;
    {
        private _m = ap_clIds get _x;
        private _gs = createGroup [west, true];
        private _gt = createGroup [east, true];
        private _y0 = 3000 + 500 * _forEachIndex;
        private _shooters = [];
        private _targets = [];
        for "_i" from 0 to 3 do {
            _shooters pushBack (_gs createUnit ["B_Soldier_F", [3000 + 15 * _i, _y0, 0], [], 0, "CAN_COLLIDE"]);
            private _v = _gt createUnit ["O_Soldier_F", [3000 + 15 * _i, _y0 + 70, 0], [], 0, "CAN_COLLIDE"];
            removeAllWeapons _v;
            _v allowDamage false;
            _targets pushBack _v;
        };
        _gs setCombatMode "BLUE";
        _shooters call ap_clEmpty;
        { _x setDir 0 } forEach _shooters;
        sleep 3;
        if (_m > 2) then { { ["moved", [_x, _m] call ap_toHC, "to", _m] call ap_log } forEach [_gs, _gt] };
        ap_clMen set [_x, [_shooters, _targets]];
        [_shooters, _targets] remoteExecCall ["ap_clPrep", _m];
    } forEach ["S", "A", "B"];
    // A's switch is 2 s after its hello; with no switch (PROTO=0, no client part) it fires all the same.
    sleep 15;
    // BLOCK=1: until A has given up.
    if (ap_block) then { sleep 75 };
    ["one", ["S", "A", "B"], 60 * ap_recMin] call ap_clRound;
    "one" call ap_clStop;
    sleep 3;
    [] call hotwash_fnc_start;
    sleep 15;
    if (ap_block) then { sleep 75 };
    ["two", ["S", "A", "B"], 20] call ap_clRound;
    if (isNil "hotwash_protocolTest" && { !ap_block }) then {
        private _a = ap_clIds get "A";
        // A clock answer from while the mission's time stood still (a briefing), with the shortest
        // round trip of all: it must not outlive the next one.
        [[time - 40], { [diag_tickTime, _this select 0] call hotwash_fnc_clockBack }] remoteExecCall ["call", _a];
        sleep 12;
        ["clock", ["S", "A"], 8, true] call ap_clRound;
        // The server's "on" reaching A 2 s after the moment it names: A must not take it as it is.
        // (Within the 5 s after which A announces itself again; the moment is after the off.)
        [_a] call hotwash_fnc_clientOff;
        sleep 3;
        isNil {
            private _from = time - 2;
            hotwash_clOn set [_a, [_from, _from, "late", ""]];
            hotwash_events pushBack ["client", (_from * 1000) toFixed 0, _a, "late", "", "on"];
            call hotwash_fnc_push;
            ["on", _from] remoteExecCall ["hotwash_fnc_clientState", _a];
        };
        sleep 20;
        ["late", ["S", "A"], 8] call ap_clRound;
        // Given to A and dead the frame after, most of them before the recorder's next look at the owners.
        private _ids = [];
        for "_i" from 1 to 4 do {
            private _v = [west, "B_Soldier_F", [5000, 5000 + 20 * _i, 0], true] call ap_aceMan;
            sleep 2;
            _ids pushBack (_v call ap_id);
            (group _v) setGroupOwner _a;
            private _t1 = time;
            waitUntil { owner _v == _a || { time - _t1 > 20 } };
            _v setDamage 1;
            sleep 1;
        };
        ["handed", _ids joinString ","] call ap_log;
    };
    private _d0 = ap_hcDisc;
    ["ckill"] call hotwash_fnc_mark;
    ["hc", "want", "killA"] call ap_log;
    _t0 = time;
    waitUntil { sleep 0.5; ap_hcDisc > _d0 || { time - _t0 > 120 } };
    (ap_clMen get "A") params ["_shooters", "_targets"];
    waitUntil { sleep 0.5; ((_shooters + _targets) findIf { !local _x }) < 0 || { time - _t0 > 180 } };
    sleep 3;
    [_shooters, _targets] call ap_clPrep;
    ["dead", ["A"], 10] call ap_clRound;
    "two" call ap_clStop;
    ["hc", "want", "stop", 1] call ap_log;
};

// ---- ap_mode "load"
// The mission's own count of the shots and hits of the fighting men, on the machine that owns
// them (the server and the headless client): what the run must hold of each ("own" lines).
ap_own = {
    ap_ownN = [0, 0];
    ap_ownF = diag_frameNo;
    addMissionEventHandler ["EachFrame", {
        {
            _x setVariable ["ap_owned", true];
            _x addEventHandler ["FiredMan", { if (local (_this select 0)) then { ap_ownN set [0, (ap_ownN select 0) + 1] } }];
            _x addEventHandler ["Hit", { if (local (_this select 0)) then { ap_ownN set [1, (ap_ownN select 1) + 1] } }];
        } forEach (allUnits select { _x getVariable ["ap_fight", false] && { !(_x getVariable ["ap_owned", false]) } });
    }];
};
ap_ownStart = { ap_ownN = [0, 0] };
ap_ownStop = { ["own", clientOwner, "fired", ap_ownN select 0, "hit", ap_ownN select 1] remoteExecCall ["ap_log", 2] };
// The headless client's frames since its last line, at the end of a window.
ap_hcWin = {
    ["hcwin", _this select 0, _this select 1, "frames", diag_frameNo - ap_ownF, "men", { local _x } count allUnits,
        "fps", round (diag_fps * 10) / 10, "fpsmin", round (diag_fpsMin * 10) / 10] remoteExecCall ["ap_log", 2];
    ap_ownF = diag_frameNo;
};
ap_loadWin = {
    params ["_mode", "_i"];
    private _zero = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    private _on = missionNamespace getVariable ["hotwash_on", false];
    private _c0 = if (_on) then { +hotwash_cost } else { _zero };
    private _s0 = missionNamespace getVariable ["hotwash_shotN", 0];
    private _fired0 = ap_firedN;
    private _f0 = diag_frameNo;
    private _w0 = diag_tickTime;
    ap_maxDt = 0;
    sleep 60;
    private _c1 = if (_on && { missionNamespace getVariable ["hotwash_on", false] }) then { +hotwash_cost } else { _zero };
    private _ms = { round (((_c1 select _this) - (_c0 select _this)) * 100000) / 100 };
    private _alive = call ap_alive;
    ["loadwin", _mode, _i, "frames", diag_frameNo - _f0, "wall", round ((diag_tickTime - _w0) * 1000) / 1000,
        "maxdt_ms", round (ap_maxDt * 10000) / 10,
        "rec_ms", round (((_c1 select 1) - (_c0 select 1) + (_c1 select 3) - (_c0 select 3)) * 100000) / 100,
        "tick_ms", 1 call _ms, "eh_ms", 3 call _ms, "ticks", (_c1 select 0) - (_c0 select 0),
        "pushes", (_c1 select 4) - (_c0 select 4), "full", (_c1 select 5) - (_c0 select 5),
        "roster_ms", 6 call _ms, "men_ms", 7 call _ms, "vehs_ms", 8 call _ms, "polls_ms", 9 call _ms, "push_ms", 10 call _ms,
        "batch_ms", round (((_c1 param [11, 0]) - (_c0 param [11, 0])) * 100000) / 100,
        "ext_ms", round (((_c1 param [12, 0]) - (_c0 param [12, 0])) * 100000) / 100,
        "shots", (missionNamespace getVariable ["hotwash_shotN", 0]) - _s0, "fired", ap_firedN - _fired0,
        "alive", count _alive, "local", { local _x } count _alive, "groups", count allGroups,
        "fps", round (diag_fps * 10) / 10] call ap_log;
    if (ap_hcId > 2) then { [_mode, _i] remoteExecCall ["ap_hcWin", ap_hcId] };
};
// Benches: each code run _k times in one unscheduled block, ms per run.
ap_benchOne = {
    params ["_name", "_code", "_k", ["_args", []]];
    private _ms = 0;
    isNil {
        private _t0 = diag_tickTime;
        for "_j" from 1 to _k do { _args call _code };
        _ms = (diag_tickTime - _t0) * 1000 / _k;
    };
    ["bench", _name, "ms", round (_ms * 1000) / 1000, "runs", _k, "men", count hotwash_men, "groups", count hotwash_groups, "vehs", count hotwash_vehs, "inflight", count hotwash_shots] call ap_log;
    sleep 1;
};
ap_benches = {
    ["men", { hotwash_men apply {
        private _v = objectParent _x;
        [(_x getVariable "hotwash_u") select 1, getPosATL _x, getDir _x, animationState _x, unitPos _x, damage _x,
            if (isNull _v) then { 0 } else { [_v] call hotwash_fnc_unit }, velocity _x]
    } }, 50] call ap_benchOne;
    ["men (the tick's)", { hotwash_men apply {
        [_x getVariable [hotwash_nv, 0], getPosATL _x, getDir _x, animationState _x, unitPos _x, damage _x,
            (objectParent _x) getVariable [hotwash_nv, 0], velocity _x]
    } }, 50] call ap_benchOne;
    ["men loop only", { hotwash_men apply { _x } }, 50] call ap_benchOne;
    ["men getPosATL", { hotwash_men apply { getPosATL _x } }, 50] call ap_benchOne;
    ["men animationState", { hotwash_men apply { animationState _x } }, 50] call ap_benchOne;
    ["men unitPos", { hotwash_men apply { unitPos _x } }, 50] call ap_benchOne;
    ["men velocity", { hotwash_men apply { velocity _x } }, 50] call ap_benchOne;
    ["men id getVariable", { hotwash_men apply { (_x getVariable "hotwash_u") select 1 } }, 50] call ap_benchOne;
    ["men objectParent", { hotwash_men apply { private _v = objectParent _x; if (isNull _v) then { 0 } else { 1 } } }, 50] call ap_benchOne;
    ["men alive filter", { hotwash_men select { alive _x } }, 50] call ap_benchOne;
    private _f = hotwash_men apply {
        private _v = objectParent _x;
        [(_x getVariable "hotwash_u") select 1, getPosATL _x, getDir _x, animationState _x, unitPos _x, damage _x,
            if (isNull _v) then { 0 } else { [_v] call hotwash_fnc_unit }, velocity _x]
    };
    private _frames = [["1000", _f], ["1250", _f], ["1500", _f], ["1750", _f]];
    ["str 4 frames", { str [(time * 1000) toFixed 0, _this, []] }, 20, _frames] call ap_benchOne;
    ["group polls (all)", { { [_x, (time * 1000) toFixed 0] call hotwash_fnc_groupPoll } forEach hotwash_groups }, 20] call ap_benchOne;
    ["group sweep", { { if (((_x getVariable ["hotwash_g", ["", 0]]) select 0) != hotwash_run && { (units _x) findIf { _x isKindOf "Man" } >= 0 }) then { 0 } } forEach allGroups }, 50] call ap_benchOne;
    ["player poll", { ["poll"] call hotwash_fnc_player }, 50] call ap_benchOne;
    ["vehicles", { { [_x, time, (time * 1000) toFixed 0] call hotwash_fnc_veh } forEach hotwash_vehs }, 50] call ap_benchOne;
    // A shot's handler pieces, 100 at a time, on a thing far off.
    ap_dummy = createVehicle ["Land_Can_V3_F", [100, 100, 0], [], 0, "CAN_COLLIDE"];
    ["100 x two addEventHandler + remove", { for "_i" from 1 to 100 do {
        private _a = ap_dummy addEventHandler ["HitPart", { 0 }];
        private _b = ap_dummy addEventHandler ["Dammaged", { 0 }];
        ap_dummy removeEventHandler ["HitPart", _a];
        ap_dummy removeEventHandler ["Dammaged", _b];
    } }, 10] call ap_benchOne;
    ["100 x setVariable [run, n]", { for "_i" from 1 to 100 do { ap_dummy setVariable ["hotwash_shot", [hotwash_run, _i]] } }, 10] call ap_benchOne;
    ["100 x hashValue", { for "_i" from 1 to 100 do { hashValue ap_dummy } }, 10] call ap_benchOne;
    ["100 x direction math", { for "_i" from 1 to 100 do {
        (velocity ap_dummy vectorAdd [1, 2, 3]) params ["_vx", "_vy", "_vz"];
        private _az = ((_vx atan2 _vy) + 360) % 360;
        private _el = _vz atan2 (sqrt (_vx * _vx + _vy * _vy));
    } }, 10] call ap_benchOne;
    deleteVehicle ap_dummy;
};
ap_phaseLoad = {
    ["load", "start", "n", ap_n, "off", ap_off, "on", ap_recMin, "hcShare", ap_hcShare, "warm", ap_warm] call ap_log;
    if (ap_hcShare > 0) then {
        ["hc", "want", "start", 1] call ap_log;
        private _t0 = time;
        waitUntil { sleep 1; (!isNil "ap_hc" && { !isNull ap_hc } && { owner ap_hc > 2 }) || { time - _t0 > 400 } };
        if (!isNil "ap_hc" && { !isNull ap_hc } && { owner ap_hc > 2 }) then { ap_hcId = owner ap_hc };
        ["hc", "session", 1, "in", "owner", ap_hcId] call ap_log;
    };
    { publicVariable _x } forEach ["ap_own", "ap_ownStart", "ap_ownStop", "ap_hcWin"];
    [] remoteExecCall ["ap_own", 0];
    for "_i" from 1 to (ap_n / 12) do { [0] call ap_spawn; [1] call ap_spawn };
    ap_fight = true;
    [] spawn ap_keepUp;
    private _vg = createGroup [west, true];
    private _veh = createVehicle ["B_MRAP_01_F", [2500, 2500, 0], [], 0, "NONE"];
    { (_vg createUnit ["B_Soldier_F", [2500, 2490, 0], [], 0, "NONE"]) moveInAny _veh } forEach [1, 2, 3];
    { (_vg addWaypoint [[2500, 2500, 0] vectorAdd _x, 0]) setWaypointType "MOVE" } forEach [[300, 0, 0], [300, 300, 0], [0, 300, 0]];
    (_vg addWaypoint [[2500, 2500, 0], 0]) setWaypointType "CYCLE";
    sleep ap_warm;
    ["load", "warm", "alive", count (call ap_alive), "local", { local _x } count (call ap_alive)] call ap_log;
    if (ap_hcId > 2) then { ["warm", 0] remoteExecCall ["ap_hcWin", ap_hcId] };
    for "_i" from 1 to ap_off do { ["off", _i] call ap_loadWin };
    private _path = [] call hotwash_fnc_start;
    ["rec", "started", _path] call ap_log;
    // Both machines count from 15 s after the start to 15 s before the end, between two marks.
    [] spawn {
        sleep 15;
        ["own_on", []] call hotwash_fnc_mark;
        [] remoteExecCall ["ap_ownStart", 0];
        sleep (ap_recMin * 60 - 30);
        ["own_off", []] call hotwash_fnc_mark;
        [] remoteExecCall ["ap_ownStop", 0];
    };
    for "_i" from 1 to ap_recMin do { ["on", _i] call ap_loadWin };
    if (ap_bench) then { call ap_benches };
    private _cost = +hotwash_cost;
    private _status = ("hotwash" callExtension ["status", []]) select 0;
    private _out = ["stop"] call hotwash_fnc_stop;
    ["rec", "status", _status] call ap_log;
    ["rec", "stopped", _out] call ap_log;
    ["rec", "cost", _cost] call ap_log;
    for "_i" from 1 to ap_off do { ["off", ap_off + _i] call ap_loadWin };
    ap_fight = false;
    if (ap_hcId > 2) then {
        private _d0 = ap_hcDisc;
        ["hc", "want", "stop", 1] call ap_log;
        private _t0 = time;
        waitUntil { sleep 1; ap_hcDisc > _d0 || { time - _t0 > 120 } };
    };
};

[] spawn {
    sleep 5;
    if (ap_mode == "rec") then { call ap_phaseRec };
    if (ap_mode == "ace") then { call ap_phaseAce };
    if (ap_mode == "acecost") then { call ap_phaseAceCost };
    if (ap_mode == "load") then { call ap_phaseLoad };
    if (ap_mode == "mchange") then { call ap_phaseMchange };
    if (ap_mode == "client") then { call ap_phaseClient };
    ["all", "done"] call ap_log;
};
