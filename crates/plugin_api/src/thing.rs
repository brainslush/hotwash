//! What is on the map, across plugins.

/// A thing on the map, by the recorder's number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum ThingId {
    /// A man (`core.unit.u`).
    Man(u32),
    /// A vehicle (`core.vehicle.veh`).
    Vehicle(u32),
    /// A group (`core.group.g`).
    Group(u32),
}
