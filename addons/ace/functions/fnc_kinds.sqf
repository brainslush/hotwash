#include "..\script_component.hpp"
// What ACE's treatments are to us, from its config: hotwash_ace_what, treatment class -> what of
// ace.treat, by the function it calls at the end (stitching: the one that runs with it), and
// hotwash_ace_items, item class -> what; and hotwash_ace_logged, the message of ACE's log -> what. A treatment that is not in there (checking the pulse, a body
// bag) is not recorded.
hotwash_ace_what = createHashMap;
hotwash_ace_items = createHashMap;
hotwash_ace_logged = createHashMapFromArray ([
    ["bandagedPatient", "bandage"],
    ["appliedTourniquet", "tourniquet"],
    ["appliedSplint", "splint"],
    ["usedItem", "medicine"],
    ["gaveIV", "iv"],
    ["CPR", "cpr"],
    ["fullHeal", "full_heal"]
] apply { [toLowerANSI ("STR_ACE_Medical_Treatment_Activity_" + (_x select 0)), _x select 1] });
private _of = createHashMapFromArray [
    ["ace_medical_treatment_fnc_bandage", "bandage"],
    ["ace_medical_treatment_fnc_tourniquet", "tourniquet"],
    ["ace_medical_treatment_fnc_tourniquetremove", "tourniquet_off"],
    ["ace_medical_treatment_fnc_splint", "splint"],
    ["ace_medical_treatment_fnc_medication", "medicine"],
    ["ace_medical_treatment_fnc_ivbag", "iv"],
    ["ace_medical_treatment_fnc_cprsuccess", "cpr"],
    ["ace_medical_treatment_fnc_fullheal", "full_heal"],
    ["ace_medical_treatment_fnc_surgicalkitprogress", "stitch"]
];
{
    private _class = _x;
    private _what = "";
    {
        if (_what == "") then { _what = _of getOrDefault [toLowerANSI getText (_class >> _x), ""] };
    } forEach ["callbackSuccess", "callbackProgress"];
    if (_what != "") then {
        hotwash_ace_what set [toLowerANSI configName _class, _what];
        if (_what in ["medicine", "iv"]) then {
            { hotwash_ace_items set [toLowerANSI _x, _what] } forEach getArray (_class >> "items");
        };
    };
} forEach ("true" configClasses (configFile >> "ace_medical_treatment_actions"));
