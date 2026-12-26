// Throwaway: the return-path load test (design 6.4). lt_config.sqf comes from run.sh.
lt_hcs = 4; lt_onS = 300; lt_offS = 120; lt_settle = 15; lt_perShooter = 5;
lt_paths = ["p1", "p2", "p2s", "p2a", "p3"]; lt_rates = [5, 50, 500]; lt_port = 3290;
if (fileExists "lt_config.sqf") then { call compile preprocessFileLineNumbers "lt_config.sqf"; };
lt_ext = "hotwash_lt";
lt_fnc_log = { diag_log text (_this select 0); };
if (isServer) then { [] execVM "lt_server.sqf"; } else { if (!hasInterface) then { [] execVM "lt_client.sqf"; }; };
