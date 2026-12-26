#include "..\script_component.hpp"
// The medical system of this server, read once at postInit into hotwash_ace_system: "ace" (ACE3
// medical, the only path so far). KAT (KAT - Advanced Medical, on top of ACE; not used yet) is the
// second path: detect it here (isClass (configFile >> "CfgPatches" >> "kat_main")) and return
// "kat"; fnc_settings records the system, and the readers of KAT's own variables and events
// branch on hotwash_ace_system.
"ace"
