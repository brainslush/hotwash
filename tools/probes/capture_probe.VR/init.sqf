// Capture probe: every machine. cp_config.sqf (written by capture_probe.sh) sets cp_mode and cp_player.
cp_mode = "vanilla"; cp_player = false;
if (fileExists "cp_config.sqf") then { call compile preprocessFileLineNumbers "cp_config.sqf"; };
call compile preprocessFileLineNumbers "cp_common.sqf";
[] call cp_fnc_missionEH;
[] call cp_fnc_loops;
[format ["[cpi] init on %1 mode=%2 ace=%3 clientOwner=%4", cp_me, cp_mode, isClass (configFile >> "CfgPatches" >> "ace_medical"), clientOwner]] call cp_fnc_line;
if (isServer) then { [] execVM "cp_server.sqf"; };
