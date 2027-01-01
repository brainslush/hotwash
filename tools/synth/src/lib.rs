//! Made-up data for tests and trials by hand.

mod ace;
mod fight;
mod map;
mod meet;
mod rows;

pub use ace::ace_tables;
pub use fight::write_fight;
pub use map::{write_map, MapPlan};
pub use meet::{meetings, write_meetings, Meeting, Walker};
