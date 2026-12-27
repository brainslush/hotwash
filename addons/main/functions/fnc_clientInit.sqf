#include "..\script_component.hpp"
// The client part, once per mission (XEH_postInit, not on the server): a player's or headless client's
// machine with the mod records its own men's shots and hits and sends them to the server once a
// second (fnc_clientPush), which leaves those men to it. Only the owner of a man is sure to get
// all his events. Nothing is asked of a server that does not record or has no mod.
hotwash_clRun = "";         // the server's run
hotwash_clRec = false;      // this machine records
hotwash_clFrom = 1e11;      // from this mission time on, s
hotwash_clOffset = 0;       // mission time minus diag_tickTime
hotwash_clClock = [];       // [diag_tickTime, round trip, offset] of the last 60 s
hotwash_clDeaf = 0;         // switched off in a row without the server hearing a row message
hotwash_clGen = 0;          // counts announcements: an older one's timers do nothing
["CAManBase", "FiredMan", {
    if (CLIENT_OWNS((_this select 0))) then {
        [CLIENT_MS, netId (_this select 0), _this] call hotwash_fnc_shot;
    };
}] call CBA_fnc_addClassEventHandler;
["CAManBase", "Hit", {
    params ["_unit", "_source", "_damage", ["_instigator", objNull]];
    if (CLIENT_OWNS(_unit)) then {
        private _by = [_instigator, _source] select (isNull _instigator);
        hotwash_events pushBack ["hit", CLIENT_MS, netId _unit, [netId _by, ""] select (isNull _by), _damage, damage _unit];
    };
}] call CBA_fnc_addClassEventHandler;
// The server's run (hotwash_live from fnc_start and fnc_stop, there for a late joiner too).
[{ [missionNamespace getVariable ["hotwash_live", []]] call hotwash_fnc_clientLive }, 1] call CBA_fnc_addPerFrameHandler;
