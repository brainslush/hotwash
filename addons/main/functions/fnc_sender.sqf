#include "..\script_component.hpp"
// Which client a remote call came from: [remoteExecutedOwner, the machine it says it is], -1 for none.
// The engine tells for a player's machine. For a call from a headless client it says 0 (seen with
// every kind of remote call): only then the message's own word counts, and only for a machine the
// server knows as a headless client. So no player can speak for another machine.
params ["_owner", "_says"];
if (_owner > 2) exitWith { _owner };
if (_owner != 0 || { _says <= 2 }) exitWith { -1 };
[-1, _says] select ((allUsers findIf {
    private _info = getUserInfo _x;
    (_info param [1, -1]) == _says && { _info param [7, false] }
}) >= 0)
