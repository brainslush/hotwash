#include "..\script_component.hpp"
// From a client with the mod, its clock measured: [protocol, version, machine, lead]. It records its own men from
// lead s on (2, more when an answer came too late), the server until then (CLIENT_HAS), so both
// change at one moment. A hello after that moment means the client never began (the answer came too
// late or not at all): that switch is taken back and a new one made. Answered with
// fnc_clientState's ["on", from when]; ["refused"] when the protocol is another or nothing records.
params [["_protocol", -1, [0]], ["_version", "", [""]], ["_says", 0, [0]], ["_lead", 2, [0]]];
if (!isServer) exitWith {};
private _m = [remoteExecutedOwner, _says] call hotwash_fnc_sender;
if (_m <= 2) exitWith {};
if (_protocol != PROTOCOL || { !(missionNamespace getVariable ["hotwash_on", false]) }) exitWith {
    diag_log text format ["[hotwash] client %1 refused: protocol %2 (here %3), addon %4; the server records its men",
        _m, _protocol, PROTOCOL, _version];
    ["refused"] remoteExecCall ["hotwash_fnc_clientState", _m];
};
private _had = hotwash_clOn getOrDefault [_m, []];
if (_had isNotEqualTo [] && { time < _had select 0 }) exitWith {
    ["on", _had select 0] remoteExecCall ["hotwash_fnc_clientState", _m];
};
if (_had isNotEqualTo []) then { [_m, false] call hotwash_fnc_clientOff };
private _from = time + ((_lead max 2) min 30);
private _uid = "";
{
    private _info = getUserInfo _x;
    if ((_info param [1, -1]) == _m) exitWith { _uid = _info param [2, ""] };
} forEach allUsers;
hotwash_clOn set [_m, [_from, _from, _uid, _version]];
hotwash_events pushBack ["client", (_from * 1000) toFixed 0, _m, _uid, _version, "on"];
// At once: the extension knows it before its first rows.
call hotwash_fnc_push;
["on", _from] remoteExecCall ["hotwash_fnc_clientState", _m];
diag_log text format ["[hotwash] client %1 records its own men from %2 s (addon %3)", _m, _from, _version];
