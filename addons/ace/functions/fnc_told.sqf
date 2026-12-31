#include "..\script_component.hpp"
// ACE's local events of a treatment, on the medic's machine: [args, how] call hotwash_ace_fnc_told
//   args: [medic, patient, body part, treatment class, item user, item, litter]
//   how: "start", "done" or "failed"
// On a client that records: a "treat" record at the end (docs/format.md, "Client message"), which
// the extension joins with what the server saw. ACE raises them for treatments through its menu;
// for its AI medics it does not, and those are the server's alone.
params ["_args", "_how"];
if (hotwash_ace_run == "" || { !hotwash_clRec } || { CLIENT_NOW < hotwash_clFrom }) exitWith {};
_args params ["_medic", "_patient", ["_part", ""], ["_class", ""], "", ["_item", ""]];
private _what = hotwash_ace_what getOrDefault [toLowerANSI _class, ""];
if (_what == "") exitWith {};
if (_how == "start") exitWith { _medic setVariable ["hotwash_ace_begun", [_patient, _class, CLIENT_MS]] };
private _now = CLIENT_MS;
(_medic getVariable ["hotwash_ace_begun", [objNull, "", _now]]) params ["_of", "_begunClass", "_start"];
_medic setVariable ["hotwash_ace_begun", nil];
if (_of != _patient || { _begunClass != _class }) then { _start = _now };
hotwash_events pushBack ["treat", _start, _now, netId _patient, netId _medic, _what, _item, toLowerANSI _part, _how == "done"];
