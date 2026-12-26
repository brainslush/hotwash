#define COMPONENT ace
#include "\z\hotwash\addons\main\script_mod.hpp"
#include "\x\cba\addons\main\script_macros.hpp"

// The public names are hotwash_ace_fnc_<name>, the files in functions\fnc_<name>.sqf.
#undef PREP
#define PREP(fncName) [QPATHTOF(functions\DOUBLES(fnc,fncName).sqf), QUOTE(DOUBLES(hotwash_ace_fnc,fncName))] call CBA_fnc_compileFunction

// The plugin's version (docs/plugins.md): a minor adds a nullable column, anything else a major.
#define PLUGIN_VERSION "1.0"
