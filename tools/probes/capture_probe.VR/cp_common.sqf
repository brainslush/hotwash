// Capture probe: functions every machine (server, headless client, player) uses.
// Line formats (all in the server RPT; the headless client and the player relay theirs):
//   [cpe] <event> <src> <on> case=<case> t=<serverTime> <details>   an event fired on machine <on>
//   [cpx] expect <case> <event> <src>                             the probe triggered it
//   [cpx] begin|end <case> ... , [cpi] info, [cps] ACE setting <name> <value>
// <src> is where the subject lives: server, hc (headless client AI), player; for markers the maker.

cp_me = if (isServer) then { "server" } else { if (hasInterface) then { "player" } else { "hc" } };
if (isNil "cp_case") then { cp_case = "start"; };
cp_seen = createHashMap;     // case|event|src -> count (detail lines capped per key)
cp_cap = 3;

cp_fnc_relayed = { diag_log text (_this select 0); };

cp_fnc_line = {
    params ["_line"];
    diag_log text _line;
    if (!isServer) then { [_line] remoteExecCall ["cp_fnc_relayed", 2]; };
};

cp_fnc_id = {
    if (isNull _this) exitWith { "null" };
    private _id = _this getVariable ["cp_id", ""];
    if (_id isEqualTo "") then { _id = if (isPlayer _this) then { "player" } else { str _this }; };  // no profile names in the log
    _id
};

// where a unit lives: player, else the cp_home the probe gave it, else by locality
cp_fnc_srcU = {
    if (isNull _this) exitWith { "null" };
    if (isPlayer _this) exitWith { "player" };
    private _h = _this getVariable ["cp_home", ""];
    if (_h isNotEqualTo "") exitWith { _h };
    if (local _this) then { cp_me } else { "remote" }
};

cp_fnc_srcG = {
    if (isNull _this) exitWith { "null" };
    if (isPlayer leader _this) exitWith { "player" };
    private _h = _this getVariable ["cp_home", ""];
    if (_h isNotEqualTo "") exitWith { _h };
    if (local _this) then { cp_me } else { "remote" }
};

cp_fnc_srcM = {
    // markers: the probe's names carry their maker (cp_m_<src>_...), a player's are _USER_DEFINED
    params ["_m"];
    if ((_m select [0, 5]) isEqualTo "cp_m_") exitWith { (_m splitString "_") select 2 };
    if ((_m select [0, 13]) isEqualTo "_USER_DEFINED") exitWith { "player" };
    "other"
};

cp_fnc_ev = {
    params ["_event", "_src", ["_details", ""], ["_cap", cp_cap]];
    private _key = format ["%1|%2|%3", cp_case, _event, _src];
    private _n = (cp_seen getOrDefault [_key, 0]) + 1;
    cp_seen set [_key, _n];
    if (_n <= _cap) then {
        [format ["[cpe] %1 %2 %3 case=%4 t=%5 n=%6 %7", _event, _src, cp_me, cp_case, serverTime toFixed 2, _n, _details]] call cp_fnc_line;
    };
};

cp_fnc_tell = {
    params ["_text"];
    hint _text;
    systemChat _text;
};

cp_fnc_run = { params ["_args", "_code"]; _args call _code; };

// ---- event handlers on units (every machine; the MP ones only from the server)
cp_fnc_projEH = {
    params ["_proj", "_src"];
    if (isNull _proj) exitWith { ["ProjNull", _src, ""] call cp_fnc_ev; };
    _proj setVariable ["cp_src", _src];
    _proj addEventHandler ["HitPart", {
        params ["_p", "_hit", "", "_pos"];
        ["ProjHitPart", _p getVariable ["cp_src", "?"], format ["hit=%1 pos=%2", _hit call cp_fnc_id, _pos apply { round _x }]] call cp_fnc_ev;
    }];
    _proj addEventHandler ["Deleted", {
        params ["_p"];
        ["ProjDeleted", _p getVariable ["cp_src", "?"], format ["pos=%1", (getPosASL _p) apply { round _x }]] call cp_fnc_ev;
    }];
};

cp_fnc_attachUnit = {
    params ["_u"];
    if (_u getVariable ["cp_eh", false]) exitWith {};
    _u setVariable ["cp_eh", true];
    _u addEventHandler ["Hit", {
        params ["_u", "_source", "_damage", "_instigator"];
        ["Hit", _u call cp_fnc_srcU, format ["unit=%1 source=%2 instigator=%3 dmg=%4", _u call cp_fnc_id, _source call cp_fnc_id, _instigator call cp_fnc_id, _damage toFixed 2]] call cp_fnc_ev;
    }];
    _u addEventHandler ["Killed", {
        params ["_u", "_killer", "_instigator"];
        ["Killed", _u call cp_fnc_srcU, format ["unit=%1 killer=%2 instigator=%3", _u call cp_fnc_id, _killer call cp_fnc_id, _instigator call cp_fnc_id]] call cp_fnc_ev;
    }];
    _u addEventHandler ["Fired", {
        params ["_u", "", "", "", "_ammo"];
        ["Fired", _u call cp_fnc_srcU, format ["unit=%1 ammo=%2", _u call cp_fnc_id, _ammo]] call cp_fnc_ev;
    }];
    _u addEventHandler ["FiredMan", {
        params ["_u", "_weapon", "", "", "_ammo", "", "_proj"];
        private _src = _u call cp_fnc_srcU;
        ["FiredMan", _src, format ["unit=%1 weapon=%2 ammo=%3 projNull=%4", _u call cp_fnc_id, _weapon, _ammo, isNull _proj]] call cp_fnc_ev;
        if ((cp_seen getOrDefault [format ["%1|FiredMan|%2", cp_case, _src], 0]) <= cp_cap) then { [_proj, _src] call cp_fnc_projEH; };
    }];
    if (isServer) then {
        // MP event handlers: added once (here, on the server); the engine runs them on every machine
        _u addMPEventHandler ["MPHit", {
            params ["_u", "_causedBy", "_damage", "_instigator"];
            ["MPHit", _u call cp_fnc_srcU, format ["unit=%1 causedBy=%2 instigator=%3 dmg=%4", _u call cp_fnc_id, _causedBy call cp_fnc_id, _instigator call cp_fnc_id, _damage toFixed 2]] call cp_fnc_ev;
        }];
        _u addMPEventHandler ["MPKilled", {
            params ["_u", "_killer", "_instigator"];
            ["MPKilled", _u call cp_fnc_srcU, format ["unit=%1 killer=%2 instigator=%3", _u call cp_fnc_id, _killer call cp_fnc_id, _instigator call cp_fnc_id]] call cp_fnc_ev;
        }];
    };
};

cp_fnc_attachGroup = {
    params ["_g"];
    if (_g getVariable ["cp_eh", false]) exitWith {};
    _g setVariable ["cp_eh", true];
    _g addEventHandler ["UnitJoined", {
        params ["_g", "_u"];
        ["UnitJoined", _g call cp_fnc_srcG, format ["group=%1 unit=%2", groupId _g, _u call cp_fnc_id]] call cp_fnc_ev;
    }];
    _g addEventHandler ["UnitLeft", {
        params ["_g", "_u"];
        ["UnitLeft", _g call cp_fnc_srcG, format ["group=%1 unit=%2", groupId _g, _u call cp_fnc_id]] call cp_fnc_ev;
    }];
    _g addEventHandler ["LeaderChanged", {
        params ["_g", "_l"];
        ["LeaderChanged", _g call cp_fnc_srcG, format ["group=%1 leader=%2", groupId _g, _l call cp_fnc_id]] call cp_fnc_ev;
    }];
};

// ---- mission event handlers and CBA events (every machine, local registration)
cp_fnc_missionEH = {
    addMissionEventHandler ["MarkerCreated", {
        params ["_m", "_channel", "_owner", "_local"];
        ["MarkerCreated", [_m] call cp_fnc_srcM, format ["marker=%1 channel=%2 owner=%3 local=%4 text=%5 type=%6", _m, _channel, _owner call cp_fnc_id, _local, markerText _m, markerType _m]] call cp_fnc_ev;
    }];
    addMissionEventHandler ["MarkerUpdated", {
        params ["_m", "_local"];
        ["MarkerUpdated", [_m] call cp_fnc_srcM, format ["marker=%1 local=%2 pos=%3 text=%4", _m, _local, (markerPos _m) apply { round _x }, markerText _m]] call cp_fnc_ev;
    }];
    addMissionEventHandler ["MarkerDeleted", {
        params ["_m", "_local"];
        ["MarkerDeleted", [_m] call cp_fnc_srcM, format ["marker=%1 local=%2", _m, _local]] call cp_fnc_ev;
    }];
    addMissionEventHandler ["PlayerConnected", {
        params ["_id", "_uid", "_name", "_jip", "_owner"];
        private _src = if ((_uid select [0, 2]) isEqualTo "HC") then { "hc" } else { if (_owner == 2) then { "serverself" } else { "player" } };
        ["PlayerConnected", _src, format ["uid=%1 name=%2 jip=%3 owner=%4", _uid, _name, _jip, _owner]] call cp_fnc_ev;
        if (isServer && { _src isEqualTo "hc" }) then { cp_hcIdEv = _owner; };
    }];
    addMissionEventHandler ["PlayerDisconnected", {
        params ["_id", "_uid", "_name", "_jip", "_owner"];
        private _src = if ((_uid select [0, 2]) isEqualTo "HC") then { "hc" } else { if (_owner == 2) then { "serverself" } else { "player" } };
        ["PlayerDisconnected", _src, format ["uid=%1 name=%2 jip=%3 owner=%4", _uid, _name, _jip, _owner]] call cp_fnc_ev;
        if (_src isEqualTo "hc") then { cp_hcGone = true; };
        if (_src isEqualTo "player") then { cp_playerGone = true; };
    }];
    addMissionEventHandler ["EntityKilled", {
        params ["_u", "_killer", "_instigator"];
        if !(_u isKindOf "CAManBase") exitWith {};
        ["EntityKilled", _u call cp_fnc_srcU, format ["unit=%1 killer=%2 instigator=%3 aceLastInstigator=%4 aceLastDamageSource=%5 aceCause=%6",
            _u call cp_fnc_id, _killer call cp_fnc_id, _instigator call cp_fnc_id,
            (_u getVariable ["ace_medical_lastInstigator", objNull]) call cp_fnc_id,
            (_u getVariable ["ace_medical_lastDamageSource", objNull]) call cp_fnc_id,
            _u getVariable ["ace_medical_causeOfDeath", "nil"]]] call cp_fnc_ev;
    }];
    addMissionEventHandler ["EntityRespawned", {
        params ["_u", "_corpse"];
        ["EntityRespawned", _u call cp_fnc_srcU, format ["unit=%1 corpse=%2", _u call cp_fnc_id, _corpse call cp_fnc_id]] call cp_fnc_ev;
    }];
    if (!isNil "CBA_fnc_addEventHandler") then {
        ["ace_unconscious", {
            params ["_u", "_state"];
            ["ace_unconscious", _u call cp_fnc_srcU, format ["unit=%1 state=%2", _u call cp_fnc_id, _state]] call cp_fnc_ev;
        }] call CBA_fnc_addEventHandler;
        ["ace_medical_woundReceived", {
            params ["_u", "_damages", "_shooter", "_ammo"];
            ["ace_medical_woundReceived", _u call cp_fnc_srcU, format ["unit=%1 damages=%2 shooter=%3 ammo=%4", _u call cp_fnc_id, _damages, _shooter call cp_fnc_id, _ammo]] call cp_fnc_ev;
        }] call CBA_fnc_addEventHandler;
        ["ace_killed", {
            params ["_u", "_cause", "_killer", "_instigator"];
            ["ace_killed", _u call cp_fnc_srcU, format ["unit=%1 cause=%2 killer=%3 instigator=%4", _u call cp_fnc_id, _cause, _killer call cp_fnc_id, _instigator call cp_fnc_id]] call cp_fnc_ev;
        }] call CBA_fnc_addEventHandler;
        ["ace_medical_death", {
            params ["_u"];
            ["ace_medical_death", _u call cp_fnc_srcU, format ["unit=%1", _u call cp_fnc_id]] call cp_fnc_ev;
        }] call CBA_fnc_addEventHandler;
    };
};

// ---- loops: attach to every unit and group this machine sees; read ACE medical variables
cp_fnc_loops = {
    [] spawn {
        while { true } do {
            { [_x] call cp_fnc_attachUnit } forEach (allUnits + allDeadMen);
            { [_x] call cp_fnc_attachGroup } forEach allGroups;
            sleep 0.5;
        };
    };
    if (isClass (configFile >> "CfgPatches" >> "ace_medical")) then {
        [] spawn {
            private _last = createHashMap;  // netId|var -> str value
            while { true } do {
                {
                    private _u = _x;
                    if (_u getVariable ["cp_watch", false]) then {
                        private _src = _u call cp_fnc_srcU;
                        {
                            if ((_x select [0, 11]) isEqualTo "ace_medical" || { _x isEqualTo "ace_isunconscious" }) then {
                                private _k = (netId _u) + "|" + _x;
                                private _v = _u getVariable _x;
                                _v = if (isNil "_v") then { "<nil>" } else { str _v };
                                if (_v isNotEqualTo (_last getOrDefault [_k, "<none>"])) then {
                                    _last set [_k, _v];
                                    ["aceVar:" + _x, _src, format ["unit=%1 v=%2", _u call cp_fnc_id, _v select [0, 160]], 2] call cp_fnc_ev;
                                };
                            };
                        } forEach (allVariables _u);
                    };
                } forEach (allUnits + allDeadMen);
                sleep 1;
            };
        };
    };
};

// ---- scripted actions run where their subject is local
cp_fnc_engage = {
    params ["_shooter", "_target"];
    (group _shooter) setCombatMode "RED";
    (group _shooter) setBehaviour "COMBAT";
    _shooter reveal [_target, 4];
    _shooter doWatch _target;
    _shooter doTarget _target;
    _shooter doFire _target;
};

cp_fnc_markers = {
    // global and local markers made on this machine (the server or the headless client)
    params ["_src", "_pos"];
    private _g = format ["cp_m_%1_g", _src];
    private _l = format ["cp_m_%1local_l", _src];
    createMarker [_g, _pos];
    _g setMarkerType "mil_dot";
    sleep 1;
    _g setMarkerPos (_pos vectorAdd [20, 0, 0]);
    _g setMarkerText "moved";
    sleep 1;
    deleteMarker _g;
    sleep 1;
    createMarkerLocal [_l, _pos];
    _l setMarkerTypeLocal "mil_dot";
    sleep 1;
    _l setMarkerPosLocal (_pos vectorAdd [20, 0, 0]);
    sleep 1;
    deleteMarkerLocal _l;
};

cp_fnc_makeGroup = {
    // a group of _n men made on this machine, with their home and ids set for every machine
    params ["_side", "_type", "_n", "_pos", "_name", "_home", ["_unarmed", false]];
    private _g = createGroup [_side, true];
    _g setVariable ["cp_home", _home, true];
    _g setGroupIdGlobal [_name];
    for "_i" from 1 to _n do {
        private _u = _g createUnit [_type, _pos vectorAdd [_i * 3, 0, 0], [], 0, "NONE"];
        _u setVariable ["cp_home", ["hc", _home] select (_home isNotEqualTo "hcmade"), true];
        _u setVariable ["cp_id", format ["%1_%2", _name, _i], true];
        if (_unarmed) then { removeAllWeapons _u; _u disableAI "PATH"; };
    };
    if (isServer) then { [_g] call cp_fnc_attachGroup; { [_x] call cp_fnc_attachUnit } forEach units _g; };
    _g
};

cp_fnc_report = {
    // locality as this machine sees it
    params ["_tag", "_units"];
    [format ["[cpi] %1 locality on %2: %3", _tag, cp_me, _units apply { [_x call cp_fnc_id, local _x, local group _x] }]] call cp_fnc_line;
};

cp_fnc_aceDamage = {
    params ["_u", "_dmg", "_part", "_instigator"];
    private _ok = [_u, _dmg, _part, "bullet", _instigator] call ace_medical_fnc_addDamageToUnit;
    [format ["[cpi] addDamageToUnit on %1 unit=%2 dmg=%3 part=%4 instigator=%5 ok=%6", cp_me, _u call cp_fnc_id, _dmg, _part, _instigator call cp_fnc_id, _ok]] call cp_fnc_line;
};
