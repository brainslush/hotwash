// Capture probe: the server's sequence of cases. Each case says what it expects ([cpx] expect);
// the events are the [cpe] lines of every machine (see cp_common.sqf).
cp_ace = isClass (configFile >> "CfgPatches" >> "ace_medical");
cp_hcIdEv = -1;
cp_hcGone = false;
cp_playerGone = false;

cp_fnc_case = {
    params ["_name", ["_expects", []]];
    cp_case = _name;
    publicVariable "cp_case";
    diag_log text format ["[cpx] begin %1 t=%2", _name, serverTime toFixed 2];
    { diag_log text format ["[cpx] expect %1 %2 %3", _name, _x select 0, _x select 1]; } forEach _expects;
    sleep 1;
};
cp_fnc_endCase = {
    diag_log text format ["[cpx] end %1 t=%2", cp_case, serverTime toFixed 2];
    cp_case = "setup_after_" + cp_case;   // the set-up for the next case (units made, transfers)
    publicVariable "cp_case";
};
cp_fnc_seen = { params ["_event", "_src"]; cp_seen getOrDefault [format ["%1|%2|%3", cp_case, _event, _src], 0] };
cp_fnc_toHC = {
    // setGroupOwner, checked: retried (1 s apart, 10 tries) until the group and all its men are remote
    params ["_g"];
    private _done = false;
    for "_try" from 1 to 10 do {
        private _ok = _g setGroupOwner cp_hcId;
        sleep 1;
        _done = groupOwner _g == cp_hcId && { (units _g) findIf { local _x } < 0 };
        diag_log text format ["[cpi] setGroupOwner %1 -> %2 try %3: %4, groupOwner now %5, men local on the server %6",
            groupId _g, cp_hcId, _try, _ok, groupOwner _g, (units _g) apply { local _x }];
        if (_done) exitWith {};
    };
    if (!_done) then { diag_log text format ["[cpx] error %1 not moved to the headless client", groupId _g]; };
};
cp_fnc_onHC = { params ["_args", "_code"]; [_args, _code] remoteExec ["cp_fnc_run", cp_hcId]; };
// the end of a fight: wait for the target's death; with ACE, an unconscious target is killed
// through ACE (lethal damage with the shooter as instigator) after the window
cp_fnc_waitKill = {
    params ["_targets", "_instigator", ["_window", 45]];
    private _t0 = time;
    waitUntil { sleep 0.5; (_targets findIf { alive _x } < 0) || { time > _t0 + _window } };
    if (cp_ace) then {
        {
            if (alive _x) then {
                diag_log text format ["[cpi] %1 alive after %2 s (uncon %3), lethal ACE damage", _x call cp_fnc_id, _window, _x getVariable ["ACE_isUnconscious", false]];
                [_x, 10, "head", _instigator] remoteExec ["cp_fnc_aceDamage", _x];
            };
        } forEach _targets;
        private _t1 = time;
        waitUntil { sleep 0.5; (_targets findIf { alive _x } < 0) || { time > _t1 + 15 } };
    };
    { if (alive _x) then { diag_log text format ["[cpi] %1 still alive, setDamage 1", _x call cp_fnc_id]; _x setDamage 1; }; } forEach _targets;
    sleep 4;
};

private _base = [4000, 4000, 0];
createMarker ["respawn_west", _base];

if (cp_ace) then {
    diag_log text format ["[cpi] ACE %1 CBA %2", getText (configFile >> "CfgPatches" >> "ace_main" >> "versionStr"), getText (configFile >> "CfgPatches" >> "cba_main" >> "versionStr")];
    {
        if ((toLowerANSI _x select [0, 11]) isEqualTo "ace_medical") then {
            diag_log text format ["[cps] %1 %2", _x, missionNamespace getVariable _x];
        };
    } forEach (missionNamespace getVariable ["cba_settings_allSettings", []]);
};

// ---- the headless client joins (capture_probe.sh starts it on this line)
["hcjoin", [["PlayerConnected", "hc"]]] call cp_fnc_case;
private _t0 = time;
waitUntil {
    sleep 1;
    if (!isNil "cp_hc" && { !isNull cp_hc } && { owner cp_hc > 2 }) then { cp_hcIdEv = owner cp_hc; };
    cp_hcIdEv > 2 || { time > _t0 + 240 }
};
if (cp_hcIdEv <= 2) exitWith { diag_log text "[cpx] error no headless client"; diag_log text "[cpx] all done"; };
cp_hcId = cp_hcIdEv;
diag_log text format ["[cpi] headless client owner %1", cp_hcId];
sleep 5;
[] call cp_fnc_endCase;

// ---- markers by script, global and local, on the server and on the headless client
private _mexp = [];
{ private _e = _x; { _mexp pushBack [_e, _x] } forEach ["server", "serverlocal", "hc", "hclocal"]; } forEach ["MarkerCreated", "MarkerUpdated", "MarkerDeleted"];
["markers", _mexp] call cp_fnc_case;
["server", _base vectorAdd [0, 100, 0]] call cp_fnc_markers;
["hc", _base vectorAdd [0, 200, 0]] remoteExec ["cp_fnc_markers", cp_hcId];
sleep 10;
[] call cp_fnc_endCase;

// ---- group changes, server groups
private _gS = [west, "B_Soldier_F", 3, [3000, 3000, 0], "gS", "server"] call cp_fnc_makeGroup;
private _gS2 = [west, "B_Soldier_F", 2, [3000, 3020, 0], "gS2", "server"] call cp_fnc_makeGroup;
sleep 2;
["join_server", [["UnitJoined", "server"], ["UnitLeft", "server"]]] call cp_fnc_case;
[(units _gS2) select 0] join _gS;
sleep 4;
[] call cp_fnc_endCase;
["select_server", [["LeaderChanged", "server"]]] call cp_fnc_case;
_gS selectLeader ((units _gS) select 1);
sleep 4;
[] call cp_fnc_endCase;
["leaderdeath_server", [["LeaderChanged", "server"], ["UnitLeft", "server"], ["Killed", "server"], ["MPKilled", "server"], ["EntityKilled", "server"]]] call cp_fnc_case;
private _l = leader _gS;
_l setDamage 1;
_t0 = time;
waitUntil { sleep 0.5; (leader _gS) != _l || { time > _t0 + 40 } };
diag_log text format ["[cpi] leaderdeath_server new leader after %1 s: %2", round (time - _t0), (leader _gS) call cp_fnc_id];
sleep 3;
[] call cp_fnc_endCase;

// ---- group changes, headless-client groups (handlers added on the server before the transfer)
private _gH = [west, "B_Soldier_F", 3, [3100, 3000, 0], "gH", "hc"] call cp_fnc_makeGroup;
private _gH2 = [west, "B_Soldier_F", 2, [3100, 3020, 0], "gH2", "hc"] call cp_fnc_makeGroup;
[_gH] call cp_fnc_toHC;
[_gH2] call cp_fnc_toHC;
sleep 4;
["gH", units _gH + units _gH2] call cp_fnc_report;
["gH", units _gH + units _gH2] remoteExec ["cp_fnc_report", cp_hcId];
sleep 2;
["join_hc", [["UnitJoined", "hc"], ["UnitLeft", "hc"]]] call cp_fnc_case;
[(units _gH2) select 0] join _gH;
sleep 4;
diag_log text format ["[cpi] join_hc gH now %1", (units _gH) apply { _x call cp_fnc_id }];
[] call cp_fnc_endCase;
["join_hc_local", [["UnitJoined", "hc"], ["UnitLeft", "hc"]]] call cp_fnc_case;
[[_gH, _gH2], { params ["_g", "_g2"]; [(units _g2) select 0] join _g; }] call cp_fnc_onHC;
sleep 4;
diag_log text format ["[cpi] join_hc_local gH now %1", (units _gH) apply { _x call cp_fnc_id }];
[] call cp_fnc_endCase;
["select_hc", [["LeaderChanged", "hc"]]] call cp_fnc_case;
[[_gH], { params ["_g"]; _g selectLeader ((units _g) select 1); }] call cp_fnc_onHC;
sleep 4;
[] call cp_fnc_endCase;
["leaderdeath_hc", [["LeaderChanged", "hc"], ["UnitLeft", "hc"], ["Killed", "hc"], ["MPKilled", "hc"], ["EntityKilled", "hc"]]] call cp_fnc_case;
_l = leader _gH;
_l setDamage 1;
_t0 = time;
waitUntil { sleep 0.5; (leader _gH) != _l || { time > _t0 + 40 } };
diag_log text format ["[cpi] leaderdeath_hc new leader after %1 s: %2", round (time - _t0), (leader _gH) call cp_fnc_id];
sleep 3;
[] call cp_fnc_endCase;

// ---- a group the headless client makes itself (the server adds its handlers once it sees it)
[[], { [west, "B_Soldier_F", 2, [3200, 3000, 0], "gC", "hcmade"] call cp_fnc_makeGroup; }] call cp_fnc_onHC;
_t0 = time;
waitUntil { sleep 0.5; (allGroups findIf { groupId _x == "gC" }) >= 0 || { time > _t0 + 15 } };
private _gC = allGroups select ((allGroups findIf { groupId _x == "gC" }) max 0);
diag_log text format ["[cpi] gC seen on the server after %1 s: %2 units %3", round (time - _t0), groupId _gC, (units _gC) apply { [_x call cp_fnc_id, local _x] }];
sleep 2;
["hcmade_join", [["UnitJoined", "hcmade"], ["UnitLeft", "hc"]]] call cp_fnc_case;
[(units _gH) select ((count units _gH) - 1)] join _gC;
sleep 4;
[] call cp_fnc_endCase;
["leaderdeath_hcmade", [["LeaderChanged", "hcmade"], ["EntityKilled", "hc"], ["MPKilled", "hc"]]] call cp_fnc_case;
_l = leader _gC;
_l setDamage 1;
_t0 = time;
waitUntil { sleep 0.5; (leader _gC) != _l || { time > _t0 + 40 } };
sleep 3;
[] call cp_fnc_endCase;

// ---- shots: a headless client's AI shoots a server AI, and the other way round
private _fireExp = {
    params ["_shooter", "_victim"];
    private _e = [["FiredMan", _shooter], ["Fired", _shooter], ["ProjHitPart", _shooter], ["ProjDeleted", _shooter],
        ["Hit", _victim], ["MPHit", _victim], ["Killed", _victim], ["MPKilled", _victim], ["EntityKilled", _victim]];
    if (cp_ace) then { _e append [["ace_medical_woundReceived", _victim], ["ace_killed", _victim], ["ace_medical_death", _victim]]; };
    _e
};
// the headless client's men are made and moved first, before anyone can see an enemy
private _gA = [west, "B_Soldier_F", 1, [5000, 5000, 0], "gA", "hc"] call cp_fnc_makeGroup;
[_gA] call cp_fnc_toHC;
private _gT = [east, "O_Soldier_F", 1, [5000, 5040, 0], "gT", "server", true] call cp_fnc_makeGroup;
sleep 2;
private _shooterA = leader _gA;
private _targetA = leader _gT;
["fire_hc_to_server", ["hc", "server"] call _fireExp] call cp_fnc_case;
[_shooterA, _targetA] remoteExec ["cp_fnc_engage", _shooterA];
[[_targetA], _shooterA] call cp_fnc_waitKill;
[] call cp_fnc_endCase;

private _gU = [east, "O_Soldier_F", 1, [5000, 5340, 0], "gU", "hc", true] call cp_fnc_makeGroup;
[_gU] call cp_fnc_toHC;
private _gB = [west, "B_Soldier_F", 1, [5000, 5300, 0], "gB", "server"] call cp_fnc_makeGroup;
sleep 2;
private _shooterB = leader _gB;
private _targetB = leader _gU;
["fire_server_to_hc", ["server", "hc"] call _fireExp] call cp_fnc_case;
[_shooterB, _targetB] call cp_fnc_engage;
[[_targetB], _shooterB] call cp_fnc_waitKill;
[] call cp_fnc_endCase;

// ---- ACE: a wound and a death through ACE on a server AI and a headless-client AI; every
// machine reads each ace_medical_* variable of the watched units every second
if (cp_ace) then {
    {
        _x params ["_home", "_instigator", "_pos"];
        private _gW = [west, "B_Soldier_F", 1, _pos, "gW" + _home, _home, true] call cp_fnc_makeGroup;
        private _w = leader _gW;
        _w setVariable ["cp_watch", true, true];
        if (_home isEqualTo "hc") then { [_gW] call cp_fnc_toHC; };
        sleep 3;
        ["acebase_" + _home] call cp_fnc_case;
        sleep 4;
        [] call cp_fnc_endCase;
        ["acewound_" + _home, [["ace_medical_woundReceived", _home], ["Hit", _home], ["MPHit", _home]]] call cp_fnc_case;
        [_w, 0.4, "leftleg", _instigator] remoteExec ["cp_fnc_aceDamage", _w];
        sleep 20;
        [] call cp_fnc_endCase;
        ["acekill_" + _home, [["EntityKilled", _home], ["Killed", _home], ["MPKilled", _home], ["ace_killed", _home], ["ace_medical_death", _home]]] call cp_fnc_case;
        [_w, 10, "head", _instigator] remoteExec ["cp_fnc_aceDamage", _w];
        _t0 = time;
        waitUntil { sleep 0.5; !alive _w || { time > _t0 + 15 } };
        if (alive _w) then { diag_log text format ["[cpi] %1 alive after lethal ACE damage (uncon %2), setDamage 1", _w call cp_fnc_id, _w getVariable ["ACE_isUnconscious", false]]; _w setDamage 1; };
        sleep 6;
        [] call cp_fnc_endCase;
    } forEach [["hc", _shooterB, [3000, 3300, 0]], ["server", _shooterA, [3100, 3300, 0]]];
};

// ---- the player part (one manual pass): see capture_probe.sh PLAYER=1
if (cp_player) then {
    private _fnc_player = { private _a = allPlayers select { !(_x isKindOf "HeadlessClient_F") }; if (_a isEqualTo []) then { objNull } else { _a select 0 } };
    private _fnc_tag = { params ["_p"]; _p setVariable ["cp_id", "player", true]; _p setVariable ["cp_watch", true, true]; };
    // the automated cases' men go first (no stray shots at the player or his targets)
    { if (!isPlayer _x) then { deleteVehicle _x; }; } forEach (allUnits + allDeadMen);
    sleep 2;
    ["player_wait", [["PlayerConnected", "player"]]] call cp_fnc_case;
    private _p = objNull;
    _t0 = time;
    waitUntil {
        sleep 2;
        _p = call _fnc_player;
        if (round (time - _t0) mod 30 == 0) then { diag_log text "[cpx] waiting for a player"; };
        !isNull _p && { alive _p } || { time > _t0 + 1800 }
    };
    if (isNull _p) exitWith { diag_log text "[cpx] error no player came"; };
    [_p] call _fnc_tag;
    private _uid = getPlayerUID _p;
    sleep 10;
    [] call cp_fnc_endCase;

    ["player_group", [["UnitJoined", "player"], ["UnitLeft", "player"]]] call cp_fnc_case;
    ["Probe: you are moved between two groups now (no action needed)."] remoteExec ["cp_fnc_tell", _p];
    private _gP = createGroup [west, true];
    _gP setVariable ["cp_home", "server", true];
    [_gP] call cp_fnc_attachGroup;
    [_p] join _gP;
    sleep 4;
    private _gP2 = createGroup [west, true];
    [_gP2] call cp_fnc_attachGroup;
    [_p] join _gP2;
    sleep 4;
    [] call cp_fnc_endCase;

    ["player_markers", [["MarkerCreated", "player"], ["MarkerUpdated", "player"], ["MarkerDeleted", "player"]]] call cp_fnc_case;
    ["Probe step 1 of 4 (2 minutes): open the map (M), double-click to place a marker, type any text, channel Global, OK. Then drag the marker to move it, then hover over it and press Delete."] remoteExec ["cp_fnc_tell", _p];
    _t0 = time;
    waitUntil { sleep 1; ((["MarkerDeleted", "player"] call cp_fnc_seen) > 0 && { (["MarkerUpdated", "player"] call cp_fnc_seen) > 0 }) || { time > _t0 + 120 } };
    sleep 5;
    [] call cp_fnc_endCase;

    private _front = { params ["_p", "_d", ["_side", 0]]; (_p getPos [_d, getDir _p]) getPos [_side, (getDir _p) + 90] };
    private _gPT = [east, "O_Soldier_F", 1, [_p, 25, -4] call _front, "gPT", "server", true] call cp_fnc_makeGroup;
    private _gPU = [east, "O_Soldier_F", 1, [_p, 25, 4] call _front, "gPU", "hc", true] call cp_fnc_makeGroup;
    [_gPU] call cp_fnc_toHC;
    { _x setDir ((_x getDir _p)); } forEach (units _gPT + units _gPU);
    sleep 3;
    private _e = [["FiredMan", "player"], ["Fired", "player"], ["ProjHitPart", "player"], ["ProjDeleted", "player"],
        ["Hit", "server"], ["MPHit", "server"], ["EntityKilled", "server"], ["Hit", "hc"], ["MPHit", "hc"], ["EntityKilled", "hc"]];
    if (cp_ace) then { _e append [["ace_medical_woundReceived", "server"], ["ace_medical_woundReceived", "hc"], ["ace_killed", "server"], ["ace_killed", "hc"]]; };
    ["player_shoots", _e] call cp_fnc_case;
    ["Probe step 2 of 4 (90 s): shoot the two red soldiers 25 m in front of you until they fall."] remoteExec ["cp_fnc_tell", _p];
    [units _gPT + units _gPU, _p, 90] call cp_fnc_waitKill;
    [] call cp_fnc_endCase;

    {
        _x params ["_home", "_step"];
        _p = call _fnc_player;
        private _gK = [east, "O_Soldier_F", 1, [_p, 60] call _front, "gK" + _home, _home] call cp_fnc_makeGroup;
        _gK setCombatMode "BLUE";   // holds fire until cp_fnc_engage (after the move to the headless client)
        private _k = leader _gK;
        if (_home isEqualTo "hc") then { [_gK] call cp_fnc_toHC; };
        sleep 3;
        private _e = [["FiredMan", _home], ["Hit", "player"], ["MPHit", "player"], ["Killed", "player"], ["MPKilled", "player"], ["EntityKilled", "player"], ["EntityRespawned", "player"]];
        if (cp_ace) then { _e append [["ace_medical_woundReceived", "player"], ["ace_unconscious", "player"], ["ace_killed", "player"]]; };
        ["player_hit_" + _home, _e] call cp_fnc_case;
        [format ["Probe step %1 of 4 (about 1 minute): stand still in the open. A red soldier 60 m in front of you shoots you; you die and respawn after 5 s. Do not shoot back.", _step]] remoteExec ["cp_fnc_tell", _p];
        [_k, _p] remoteExec ["cp_fnc_engage", _k];
        _t0 = time;
        waitUntil { sleep 0.5; !alive _p || { time > _t0 + 40 } };
        if (alive _p) then {
            diag_log text format ["[cpi] player alive after 40 s (uncon %1), lethal damage", _p getVariable ["ACE_isUnconscious", false]];
            if (cp_ace) then { [_p, 10, "head", _k] remoteExec ["cp_fnc_aceDamage", _p]; } else { _p setDamage 1; };
            _t0 = time;
            waitUntil { sleep 0.5; !alive _p || { time > _t0 + 15 } };
            if (alive _p) then { _p setDamage 1; };
        };
        deleteVehicle _k;
        _t0 = time;
        waitUntil { sleep 1; _p = call _fnc_player; (!isNull _p && { alive _p }) || { time > _t0 + 60 } };
        if (!isNull _p) then { [_p] call _fnc_tag; };
        sleep 5;
        [] call cp_fnc_endCase;
    } forEach [["server", "3a"], ["hc", "3b"]];

    ["player_rejoin", [["PlayerDisconnected", "player"], ["PlayerConnected", "player"]]] call cp_fnc_case;
    ["Probe step 4 of 4 (2 minutes): press Esc, Abort (back to the lobby or server browser), then join this server and the same slot again."] remoteExec ["cp_fnc_tell", _p];
    cp_playerGone = false;
    _t0 = time;
    waitUntil { sleep 1; cp_playerGone || { time > _t0 + 180 } };
    _t0 = time;
    waitUntil { sleep 2; _p = call _fnc_player; (!isNull _p && { alive _p }) || { time > _t0 + 240 } };
    sleep 10;
    if (!isNull _p) then { ["Probe done, thank you. You can leave now."] remoteExec ["cp_fnc_tell", _p]; };
    [] call cp_fnc_endCase;
};

// ---- the headless client leaves (capture_probe.sh stops it on the request line)
["hcleave", [["PlayerDisconnected", "hc"]]] call cp_fnc_case;
diag_log text "[cpx] request hc-stop";
_t0 = time;
waitUntil { sleep 1; cp_hcGone || { time > _t0 + 60 } };
sleep 3;
[] call cp_fnc_endCase;
diag_log text "[cpx] all done";
