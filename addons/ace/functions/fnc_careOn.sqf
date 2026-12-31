#include "..\script_component.hpp"
// From now on the server follows a man's care (fnc_care): [unit, known] call hotwash_ace_fnc_careOn.
// hotwash_ace_log is 0 while ACE has no log of him.
// known: what ACE has of him is from before the run, so none of it is a treatment; else he starts
// as a man without any. His state as it is gives his first ace.body row, if he is not well.
params ["_unit", "_known"];
_unit setVariable ["hotwash_ace_cr", hotwash_ace_run];
_unit setVariable ["hotwash_ace_log", if (_known) then { +(_unit getVariable ["ace_medical_log_activity", 0]) } else { 0 }];
_unit setVariable ["hotwash_ace_card", if (_known) then { +(_unit getVariable ["ace_medical_triageCard", []]) } else { [] }];
private _none = [0, 0, 0, 0, 0, 0];
_unit setVariable ["hotwash_ace_st", [_none, _none, _none, _none]];
_unit setVariable ["hotwash_ace_bd", [[false, 0, 0, 0, 0], 0]];
_unit setVariable ["hotwash_ace_q", [0, false, time, 0]];
_unit setVariable ["hotwash_ace_ch", []];
_unit setVariable ["hotwash_ace_pd", []];
_unit setVariable ["hotwash_ace_ill", false];
ADD_TO_HALF(hotwash_ace_care,_unit);
if (_known) then {
    [_unit] call hotwash_ace_fnc_body;
    // What that took for new.
    _unit setVariable ["hotwash_ace_ch", []];
    _unit setVariable ["hotwash_ace_pd", []];
};
