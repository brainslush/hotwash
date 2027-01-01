// Before any postInit: the check's config.sqf (written by tools/probes/rec_check.sh), the demo plugin's handlers,
// and on the server a marker made before the run starts (the start scan's create row).
ap_n = 60;
ap_mode = "rec";
ap_recMin = 10;
ap_recLeanAt = 2;
ap_player = false;
ap_preset = "";
// load mode (rec_check.sh MODE load): off minutes each side, every n-th group to the headless
// client (0 none), warm-up seconds, the benches before the stop.
ap_off = 2;
ap_hcShare = 4;
ap_warm = 60;
ap_bench = false;
// mchange mode: the server.cfg's serverCommandPassword, the command between the plays, and
// whether the recorder's Ended/MPEnded handlers are removed before it.
ap_cmdPw = "";
ap_mcmd = "#restart";
ap_noEnd = false;
// client mode with BLOCK=1: A's rows never reach the server (below).
ap_block = false;
if (fileExists "config.sqf") then { call compile preprocessFileLineNumbers "config.sqf" };
// The SQF plugin demo (tools/probes/plugin_example/demo.sqf, copied in by rec_check.sh): its
// hotwash_started handler before the run starts.
if (fileExists "demo.sqf") then { call compile preprocessFileLineNumbers "demo.sqf" };
if (ap_block) then {
    ["hotwash_client_on", { [hotwash_clPfh] call CBA_fnc_removePerFrameHandler }] call CBA_fnc_addEventHandler;
};
if (isServer) then {
    createMarker ["ap_pre", [900, 900]];
    "ap_pre" setMarkerType "mil_flag";
    "ap_pre" setMarkerText "before the start";
    // Made before the start and hidden 3 frames after it, as a mission's init may do.
    createMarker ["ap_h2", [950, 900]];
    "ap_h2" setMarkerShape "ELLIPSE";
    // The same, and deleted before the recorder has written it.
    createMarker ["ap_h6", [975, 900]];
    "ap_h6" setMarkerShape "ELLIPSE";
    ["hotwash_started", {
        [{ "ap_h2" setMarkerAlpha 0; "ap_h6" setMarkerAlpha 0 }, [], 3] call CBA_fnc_execAfterNFrames;
        [{ deleteMarker "ap_h6" }, [], 6] call CBA_fnc_execAfterNFrames;
    }] call CBA_fnc_addEventHandler;
};
