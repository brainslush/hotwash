// The SQF plugin "demo" (docs/plugins.md), loaded by a mission's preInit on the server
// (tools/probes/rec_check.sh copies it into rec_check.VR, fn_preInit.sqf runs it):
// - registers demo.ping in hotwash_started: once a second a random living man (u, from
//   hotwash_fnc_id: joins core.unit), his group (g: core.group) and how many men live;
// - records demo.nope, never registered: "[hotwash] unknown table demo.nope" once, the rows dropped;
// - records two demo.ping rows with an object (objNull) in them: refused, false both, one
//   "[hotwash] demo.ping: a row with a value ..." line ("[demo] object rows [false,false]");
// - tries to register demo.late after the first push: refused ("[demo] late register false"),
//   and three malformed registers at the start ("[demo] bad registers [false,false,false]");
// - stops its ticks in hotwash_stopping, its last ping in the run's last push.
if (!isServer) exitWith {};
["hotwash_started", {
    params ["_run"];
    // refused with a log line each, no script error: a bad plugin name, a version that is a
    // number, a nullable flag that is a string
    private _bad = [
        ["Demo", "1.0", [["ping", [["u", "U32"]]]]] call hotwash_fnc_register,
        ["demo", 1, [["ping", [["u", "U32"]]]]] call hotwash_fnc_register,
        ["demo", "1.0", [["bad", [["u", "U32", "yes"]]]]] call hotwash_fnc_register
    ];
    diag_log text format ["[demo] bad registers %1", _bad];
    private _ok = ["demo", "1.0", [
        ["ping", [["u", "U32", true], ["g", "U32", true], ["alive", "U32"]]]
    ]] call hotwash_fnc_register;
    diag_log text format ["[demo] %1 registered %2; run %3; ids of null %4", _run, _ok,
        [] call hotwash_fnc_run, [[objNull] call hotwash_fnc_id, [grpNull] call hotwash_fnc_id]];
    demo_n = 0;
    demo_pfh = [{
        demo_n = demo_n + 1;
        private _men = allUnits select { alive _x };
        if (_men isEqualTo []) then {
            ["demo.ping", [nil, nil, 0]] call hotwash_fnc_record;
        } else {
            private _m = selectRandom _men;
            ["demo.ping", [[_m] call hotwash_fnc_id, [group _m] call hotwash_fnc_id, count _men]] call hotwash_fnc_record;
        };
        ["demo.nope", [demo_n]] call hotwash_fnc_record;
        if (demo_n == 3) then {
            private _obj = [["demo.ping", [objNull, nil, 0]] call hotwash_fnc_record, ["demo.ping", [1, [grpNull], 0]] call hotwash_fnc_record];
            diag_log text format ["[demo] object rows %1", _obj];
        };
        if (demo_n == 5) then {
            private _late = ["demo", "1.0", [["late", [["x", "U32"]]]]] call hotwash_fnc_register;
            diag_log text format ["[demo] late register %1", _late];
        };
    }, 1] call CBA_fnc_addPerFrameHandler;
}] call CBA_fnc_addEventHandler;
["hotwash_stopping", {
    params ["_run"];
    [demo_pfh] call CBA_fnc_removePerFrameHandler;
    diag_log text format ["[demo] %1 stopping after %2 pings", _run, demo_n];
}] call CBA_fnc_addEventHandler;
