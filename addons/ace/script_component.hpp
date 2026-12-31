#define COMPONENT ace
#include "\z\hotwash\addons\main\script_mod.hpp"
#include "\x\cba\addons\main\script_macros.hpp"

// The public names are hotwash_ace_fnc_<name>, the files in functions\fnc_<name>.sqf.
#undef PREP
#define PREP(fncName) [QPATHTOF(functions\DOUBLES(fnc,fncName).sqf), QUOTE(DOUBLES(hotwash_ace_fnc,fncName))] call CBA_fnc_compileFunction

// The plugin's version (docs/plugins.md): a minor adds a table or a nullable column, anything else a major.
#define PLUGIN_VERSION "1.1"

// Now as a row's t on the server, as in the core (addons/main/script_component.hpp).
#define NOW_MS ((time * 1000) toFixed 0)
// Into the smaller of a list's two halves (fnc_poll).
#define ADD_TO_HALF(LIST,UNIT) ((LIST select (parseNumber (count (LIST select 0) > count (LIST select 1)))) pushBack UNIT)
// ACE's parts of the body in its order: a bit of ace.body each, the head 1.
#define PARTS ["head", "body", "leftarm", "rightarm", "leftleg", "rightleg"]
