#include "..\script_component.hpp"
// The run (design 5.1), for a native plugin's extension:
//   [] call hotwash_fnc_run
// returns [run_id, run_dir, t0_ms], t0_ms the mission time at the start in ms as a decimal string
// (as every t; str keeps only six digits); [] when not recording. The same as the extension's
// "hotwash" callExtension ["run", []] ({"run", "dir", "t0"} as JSON).
if !(missionNamespace getVariable ["hotwash_on", false]) exitWith { [] };
[hotwash_run, hotwash_path, hotwash_t0]
