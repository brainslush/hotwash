#define COMPONENT main
#include "script_mod.hpp"
#include "\x\cba\addons\main\script_macros.hpp"

// The public names are hotwash_fnc_<name> (not CBA's <prefix>_<component>_fnc_<name>), the files in
// functions\fnc_<name>.sqf.
#undef PREP
#define PREP(fncName) [QPATHTOF(functions\DOUBLES(fnc,fncName).sqf), QUOTE(TRIPLES(PREFIX,fnc,fncName))] call CBA_fnc_compileFunction
#define AFUNC(fncName) TRIPLES(PREFIX,fnc,fncName)

// The extension: "hotwash" loads hotwash_x64.so / hotwash_x64.dll (the engine adds _x64; "hotwash_x64" is not found).
#define EXT "hotwash"

// Now as the rows' t: ms of the mission's time (from 0 at the mission's start; serverTime, the
// server's uptime, is kept for client stamps) as a decimal string (str keeps six significant digits).
#define NOW_MS ((time * 1000) toFixed 0)
