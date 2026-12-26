#include "..\script_component.hpp"
// ace_medical_woundReceived, a local event: on the server only for the server's own units
// (headless-client and player units raise it on their machine, which the server never sees). It
// names the shooter and ammo; the wounds ACE makes of it are read the next frame (fnc_wound), so
// the order of ACE's own handler and this one does not matter.
params ["_unit", "", "_shooter", "_ammo"];
if (hotwash_ace_run == "") exitWith {};
_unit setVariable ["hotwash_ace_hit", [time, _shooter, _ammo]];
[{
    private _t0 = diag_tickTime;
    _this call hotwash_ace_fnc_wound;
    if (!isNil "hotwash_cost") then { hotwash_cost set [3, (hotwash_cost select 3) + diag_tickTime - _t0] };
}, [_unit]] call CBA_fnc_execNextFrame;
