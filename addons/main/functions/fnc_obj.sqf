#include "..\script_component.hpp"
// A mission object when first seen (a simple object, Static or Thing; men and vehicles are
// tracked as units), by the start scan or, for one created later, the next push: its number for
// the run (hotwash_o), then the obj record with the bottom of its boundingBoxReal box as a
// counter-clockwise ring of [x, y] and the box's lowest and highest points ASL, and for one no
// longer alive its objgone destroyed. Anything else, or an object already numbered in this run,
// is left alone. CBA's namespace objects are Static simple objects with no extent, so their
// class is left out by name.
params ["_e"];
if (isNull _e || { _e isKindOf "AllVehicles" } || { _e isKindOf "CBA_NamespaceDummy" }
    || { !(isSimpleObject _e || { _e isKindOf "Static" } || { _e isKindOf "Thing" }) }) exitWith {};
if (((_e getVariable ["hotwash_o", ["", 0]]) select 0) == hotwash_run) exitWith {};
hotwash_objN = hotwash_objN + 1;
private _o = hotwash_objN;
_e setVariable ["hotwash_o", [hotwash_run, _o]];
private _simple = isSimpleObject _e;
// A deleted simple object is null with its variables gone: the number is kept beside it.
if (_simple) then { hotwash_simple pushBack [_e, _o] };
private _class = typeOf _e;
if (_class == "") then { _class = (getModelInfo _e) select 0 };
(boundingBoxReal _e) params ["_lo", "_hi"];
_lo params ["_x0", "_y0", "_z0"];
_hi params ["_x1", "_y1", "_z1"];
private _bottom = [[_x0, _y0, _z0], [_x1, _y0, _z0], [_x1, _y1, _z0], [_x0, _y1, _z0]] apply { _e modelToWorldWorld _x };
private _top = [[_x0, _y0, _z1], [_x1, _y0, _z1], [_x1, _y1, _z1], [_x0, _y1, _z1]] apply { _e modelToWorldWorld _x };
private _zs = (_bottom + _top) apply { _x select 2 };
private _tms = NOW_MS;
hotwash_events pushBack ["obj", _tms, _o, _class, _simple,
    _bottom apply { [_x select 0, _x select 1] }, selectMin _zs, selectMax _zs];
// Destroyed before the start scan or before the push after its creation: EntityKilled came when
// it had no number.
if (!_simple && { !alive _e }) then { hotwash_events pushBack ["objgone", _tms, _o, "destroyed"] };
