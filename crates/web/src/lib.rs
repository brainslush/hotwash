//! The viewer's front end. So far the map and the drawing.

mod contour;
#[cfg(target_arch = "wasm32")]
mod ground;
mod heights;
mod look;
#[cfg(target_arch = "wasm32")]
mod render;
mod shade;
mod shapes;
mod version;
mod view;
mod wanted;

pub use contour::{contour_step, contours, Contours};
#[cfg(target_arch = "wasm32")]
pub use ground::{Ground, GroundError};
pub use heights::{PieceError, PieceHeights};
pub use look::Look;
#[cfg(target_arch = "wasm32")]
pub use render::{Event, NoWebGl2, Render};
pub use shade::paint;
pub use shapes::{Shape, ShapeKind, Shapes, ShapesError};
pub use version::{choose, MapNote};
pub use view::{exact_rocks, Camera, Grid, GridError, PieceId, PiecePlace, Screen};
pub use wanted::{Ask, Wanted};
