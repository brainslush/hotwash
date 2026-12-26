#include "..\script_component.hpp"
// One extension command: [cmd, args] call hotwash_fnc_extCall returns [result, code]; code 0 is
// success, anything else is logged ([message, 9] for an error, docs/format.md "Push batch").
params ["_cmd", ["_args", []]];
private _ret = EXT callExtension [_cmd, _args];
// Defaults for an answer without them (no extension loaded).
_ret params [["_result", ""], ["_code", 0]];
if (_code != 0) then {
    diag_log text format ["[hotwash] %1 failed code=%2 result=%3", _cmd, _code, _result];
};
[_result, _code]
