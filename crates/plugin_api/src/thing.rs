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
    /// The men who are near this man, him included, of whatever group. Who they are depends on the
    /// time and on how far away the map is seen from, so a click picks what they belong to
    /// ([`crate::Scene::picks`]).
    Cluster(u32),
}
