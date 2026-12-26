#include "..\script_component.hpp"
// One man's raw state for a frame (docs/format.md, push batch): [u, [x, y, z], heading, anim,
// unitPos, damage, vehicle, velocity]. fnc_tick inlines the same per man; fnc_killed sends it at
// his death. Which states become samples is the movement rule's, in the extension's writer.
params ["_u"];
private _v = objectParent _u;
[(_u getVariable ["hotwash_u", ["", 0]]) select 1, getPosATL _u, getDir _u, animationState _u, unitPos _u, damage _u,
    if (isNull _v) then { 0 } else { [_v] call hotwash_fnc_unit }, velocity _u]
