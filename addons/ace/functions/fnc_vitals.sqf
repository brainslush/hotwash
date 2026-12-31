#include "..\script_component.hpp"
// A man's vitals, server only: [unit] call hotwash_ace_fnc_vitals, every 20 s. An ace.vitals row
// while he is not well, then one more. ACE shares another machine's men's only every 10 to 20 s.
params ["_unit"];
private _blood = _unit getVariable ["ace_medical_bloodVolume", 6];
private _isIll = _blood < 6
    || { ((_unit getVariable "hotwash_ace_st") select 0) findIf { _x > 0.001 } >= 0 }
    || { _unit getVariable ["ACE_isUnconscious", false] }
    || { _unit getVariable ["ace_medical_inCardiacArrest", false] };
private _wasIll = _unit getVariable ["hotwash_ace_ill", false];
_unit setVariable ["hotwash_ace_ill", _isIll];
if !(_isIll || _wasIll) exitWith {};
(_unit getVariable ["ace_medical_bloodPressure", [80, 120]]) params ["_low", "_high"];
["ace.vitals", [
    [_unit] call hotwash_fnc_id,
    _blood,
    _unit getVariable ["ace_medical_heartRate", 80],
    _low,
    _high,
    _unit getVariable ["ace_medical_pain", 0],
    _unit getVariable "ace_medical_spo2"
]] call hotwash_fnc_record;
