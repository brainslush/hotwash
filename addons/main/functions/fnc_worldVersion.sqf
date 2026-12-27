#include "..\script_component.hpp"
// The version of a terrain: [world] call hotwash_fnc_worldVersion, by default of the one played.
// It is the checksum (SHA-1, 40 lower-case hex digits) of the PBO that holds the world file, as a
// map pack of the terrain names it; "" when unknown, which is logged.
params [["_world", worldName]];
private _file = toLowerANSI getText (configFile >> "CfgWorlds" >> _world >> "worldName");
if (_file select [0, 1] == "\") then { _file = _file select [1] };
// The longest prefix is the PBO's: the game lists "a3\" beside "a3\map_altis\". Of several PBOs
// with one prefix it lists only the one it uses.
private _pbo = "";
private _version = "";
{
    _x params ["_prefix", "", "", "", ["_checksum", ""]];
    _prefix = toLowerANSI _prefix;
    if (count _prefix > count _pbo && { _file find _prefix == 0 }) then {
        _pbo = _prefix;
        _version = toLowerANSI _checksum;
    };
} forEach allAddonsInfo;
if (_version regexMatch "[0-9a-f]{40}") exitWith { _version };
private _why = [format ["%1 has the checksum ""%2""", _pbo, _version], format ["no PBO holds ""%1""", _file]] select (_pbo == "");
diag_log text format ["[hotwash] no terrain version for %1: %2", _world, _why];
""
