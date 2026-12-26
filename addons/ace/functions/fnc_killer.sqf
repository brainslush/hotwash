#include "..\script_component.hpp"
// hotwash_fnc_killerHook (the core's kill, addons/main/functions/fnc_killed.sqf): [unit, killer,
// instigator] -> [killer, instigator]. For the server's own man killed by ACE (a cause other than
// #scripted) ACE's last damage source and instigator, as ACE's own Killed handler gives them. A
// remote man keeps EntityKilled's: ACE kills through setHitPointDamage with that source and
// instigator, so the server's EntityKilled names them (capture probe), and lastInstigator is not
// shared. A #scripted death (setDamage) keeps the engine's (the unit itself, nobody).
// Inert (the engine's) when this run's ace tables were not registered (hotwash_ace_run empty).
params ["_unit", "_killer", "_instigator"];
if (hotwash_ace_run == "") exitWith { [_killer, _instigator] };
if (!local _unit || { !(_unit isKindOf "CAManBase") }) exitWith { [_killer, _instigator] };
if ((_unit getVariable ["ace_medical_causeOfDeath", "#scripted"]) == "#scripted") exitWith { [_killer, _instigator] };
[_unit getVariable ["ace_medical_lastDamageSource", _killer], _unit getVariable ["ace_medical_lastInstigator", _instigator]]
