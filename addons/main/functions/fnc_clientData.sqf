#include "..\script_component.hpp"
// From a client that records: its rows as text (docs/format.md, "Client message"), handed to the
// extension unread, with who sent it and when it came.
params [["_text", "", [""]], ["_says", 0, [0]]];
if (!isServer || { !(missionNamespace getVariable ["hotwash_on", false]) }) exitWith {};
private _t0 = diag_tickTime;
private _m = [remoteExecutedOwner, _says] call hotwash_fnc_sender;
if (_m <= 2) exitWith {};
private _c = hotwash_clOn getOrDefault [_m, []];
if (_c isNotEqualTo []) then { _c set [1, time max (_c select 1)] };
(["client", [str _m, NOW_MS, _text]] call hotwash_fnc_extCall) params ["_res"];
if (_res == "full") then { hotwash_cost set [5, (hotwash_cost select 5) + 1] };
hotwash_cost set [3, (hotwash_cost select 3) + diag_tickTime - _t0];
