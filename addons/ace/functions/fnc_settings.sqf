#include "..\script_component.hpp"
// The ace.settings rows (design 6.5): every ACE medical setting as the server has it (names
// starting ace_medical, without ace_medical_gui_*, each client's own), name and value (JSON), then
// three rows of the plugin's own:
//   ace_mode     "basic" | "advanced" | "custom": the ten settings the two presets differ in
//                (capture probe, tools/probes/capture_probe_presets/) all equal to ACE's wiki
//                "Basic" preset, all equal to ACE's defaults (the full model; the values of ACE
//                3.21.3, read on the dev server by the capture probe: a later ACE that changes a
//                default makes an unchanged server "custom"), else custom
//   ace_version  ACE's version (ace_main's versionStr)
//   ace_system   hotwash_ace_system ("ace"; "kat" once fnc_system detects it)
// The plugin contract has no way to add to run.json's tags (the run record is written at the
// start, before hotwash_started), so the mode is this row, not a tag.
private _json = { if (isNil "_this") then { nil } else { if (_this isEqualType "") then { [_this] call CBA_fnc_encodeJSON } else { _this } } };
private _names = (missionNamespace getVariable ["cba_settings_allSettings", []]) select {
    private _l = toLowerANSI _x;
    (_l select [0, 11]) == "ace_medical" && { (_l select [0, 16]) != "ace_medical_gui_" }
};
_names sort true;
{
    ["ace.settings", [_x, (missionNamespace getVariable _x) call _json]] call hotwash_fnc_record;
} forEach _names;

private _presets = [
    ["basic", [
        ["ace_medical_AIDamageThreshold", 0.2], ["ace_medical_playerDamageThreshold", 3.5],
        ["ace_medical_bleedingCoefficient", 0.25], ["ace_medical_fatalDamageSource", 1],
        ["ace_medical_fractures", 0], ["ace_medical_limping", 0],
        ["ace_medical_statemachine_fatalInjuriesPlayer", 2], ["ace_medical_treatment_advancedBandages", 0],
        ["ace_medical_treatment_advancedDiagnose", 0], ["ace_medical_treatment_advancedMedication", false]
    ]],
    ["advanced", [
        ["ace_medical_AIDamageThreshold", 1], ["ace_medical_playerDamageThreshold", 1],
        ["ace_medical_bleedingCoefficient", 1], ["ace_medical_fatalDamageSource", 2],
        ["ace_medical_fractures", 1], ["ace_medical_limping", 1],
        ["ace_medical_statemachine_fatalInjuriesPlayer", 0], ["ace_medical_treatment_advancedBandages", 1],
        ["ace_medical_treatment_advancedDiagnose", 2], ["ace_medical_treatment_advancedMedication", true]
    ]]
];
private _same = {
    params ["_name", "_want"];
    private _v = missionNamespace getVariable _name;
    if (isNil "_v") exitWith { false };
    if (_v isEqualType 0 && { _want isEqualType 0 }) exitWith { abs (_v - _want) < 1e-6 };
    _v isEqualTo _want
};
private _i = _presets findIf { ((_x select 1) findIf { !(_x call _same) }) < 0 };
private _mode = if (_i < 0) then { "custom" } else { (_presets select _i) select 0 };
private _version = getText (configFile >> "CfgPatches" >> "ace_main" >> "versionStr");
["ace.settings", ["ace_mode", _mode call _json]] call hotwash_fnc_record;
["ace.settings", ["ace_version", _version call _json]] call hotwash_fnc_record;
["ace.settings", ["ace_system", hotwash_ace_system call _json]] call hotwash_fnc_record;
diag_log text format ["[hotwash_ace] recording ACE %1 (%2), mode %3, %4 settings", _version, hotwash_ace_system, _mode, count _names];
