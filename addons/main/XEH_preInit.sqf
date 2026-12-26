#include "script_component.hpp"
// The functions (hotwash_fnc_<name>) and the CBA settings (design 6.1), read when a run starts. Every
// setting is global, so in a mission's cba_settings.sqf (description.ext
// cba_settings_hasSettingsFile = 1) a plain `hotwash_enabled = true;` loses to the server's value,
// even its default: mission authors write `force hotwash_enabled = true;`, which wins unless the
// server forces the setting twice (`force force`).
ADDON = false;
#include "XEH_PREP.hpp"

private _cat = "hotwash";
["hotwash_enabled", "CHECKBOX", ["Record", "Record every mission on this server from its start (server only)."],
    _cat, false, 1] call CBA_fnc_addSetting;
["hotwash_dir", "EDITBOX", ["Runs folder", "Where runs go; empty: HOTWASH_RUNS in the extension's environment, else hotwash-runs in the server's folder."],
    _cat, "", 1] call CBA_fnc_addSetting;
["hotwash_minPlayers", "SLIDER", ["Players to start", "The run starts once this many players (headless clients not counted) are in; 0 at once."],
    _cat, [0, 200, 1, 0], 1] call CBA_fnc_addSetting;
["hotwash_partSeconds", "SLIDER", ["Part seconds", "Span of one Parquet part per table."],
    _cat, [10, 600, 60, 0], 1] call CBA_fnc_addSetting;
["hotwash_devM", "SLIDER", ["Movement: metres off", "A man's sample once he is this far off his dead-reckoned track."],
    _cat, [0.1, 10, 1, 2], 1] call CBA_fnc_addSetting;
["hotwash_turnDeg", "SLIDER", ["Movement: turn degrees", "A sample once he turned this far."],
    _cat, [1, 180, 20, 0], 1] call CBA_fnc_addSetting;
["hotwash_gapS", "SLIDER", ["Movement: longest gap s", "A sample at least this often."],
    _cat, [1, 120, 10, 0], 1] call CBA_fnc_addSetting;
["hotwash_dmgStep", "SLIDER", ["Movement: damage step", "A sample once his damage changed this much."],
    _cat, [0.01, 1, 0.05, 2], 1] call CBA_fnc_addSetting;

ADDON = true;
