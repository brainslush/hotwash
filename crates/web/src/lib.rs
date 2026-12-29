//! The viewer's front end. So far the map, the drawing and the table inspector.

#[cfg(target_arch = "wasm32")]
mod api;
mod contour;
mod details;
#[cfg(target_arch = "wasm32")]
mod ground;
mod heights;
#[cfg(target_arch = "wasm32")]
mod inspector;
mod look;
mod picture;
#[cfg(target_arch = "wasm32")]
mod render;
mod shade;
mod shapes;
mod table_page;
mod version;
mod view;
mod wanted;

#[cfg(target_arch = "wasm32")]
pub use api::{details, table, ApiError, Rows};
pub use contour::{contour_step, contours, Contours};
pub use details::{DetailsError, RunDetails, TableInfo};
#[cfg(target_arch = "wasm32")]
pub use ground::{Ground, GroundError};
pub use heights::{PieceError, PieceHeights};
#[cfg(target_arch = "wasm32")]
pub use inspector::{Inspector, InspectorPlace};
pub use look::Look;
pub use picture::{Part, Picture, Problem};
#[cfg(target_arch = "wasm32")]
pub use render::{Event, NoWebGl2, Render};
pub use shade::paint;
pub use shapes::{Shape, ShapeKind, Shapes, ShapesError};
pub use table_page::TablePage;
pub use version::{choose, MapNote};
pub use view::{exact_rocks, Camera, Grid, GridError, PieceId, PiecePlace, Screen};
pub use wanted::{Ask, Wanted};
