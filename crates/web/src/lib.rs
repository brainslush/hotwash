//! The viewer's front end: the map, the drawing, the table inspector and the page ([`start`], for
//! the browser only, with [`CSS`]).

#[cfg(target_arch = "wasm32")]
mod api;
mod choices;
mod clock;
mod contour;
mod css;
mod details;
mod glide;
#[cfg(target_arch = "wasm32")]
mod ground;
mod heights;
#[cfg(target_arch = "wasm32")]
mod inspector;
mod link;
mod look;
mod minutes;
mod names;
#[cfg(target_arch = "wasm32")]
mod page;
mod picture;
mod player;
#[cfg(target_arch = "wasm32")]
mod render;
#[cfg(target_arch = "wasm32")]
mod run_data;
mod shade;
mod shapes;
#[cfg(target_arch = "wasm32")]
mod stage;
mod table_page;
mod timeline;
mod version;
mod view;
mod waiting;
mod wanted;

#[cfg(target_arch = "wasm32")]
pub use api::{details, runs, table, ApiError, Rows};
pub use choices::Choices;
pub use clock::clock;
pub use contour::{contour_step, contours, Contours};
pub use css::CSS;
pub use details::{DetailsError, RunDetails, RunSummary, TableInfo};
pub use glide::{Glide, Going};
#[cfg(target_arch = "wasm32")]
pub use ground::{Ground, GroundError};
pub use heights::{PieceError, PieceHeights};
#[cfg(target_arch = "wasm32")]
pub use inspector::{Inspector, InspectorPlace};
pub use link::{Address, Link};
pub use look::Look;
pub use minutes::{Span, There};
pub use names::{Names, PlaceName, Spot};
#[cfg(target_arch = "wasm32")]
pub use page::start;
pub use picture::{Part, Picture, Problem};
pub use player::{Player, Speed, UnknownSpeed};
#[cfg(target_arch = "wasm32")]
pub use render::{Event, NoWebGl2, Render};
pub use shade::paint;
pub use shapes::{Shape, ShapeKind, Shapes, ShapesError};
pub use table_page::TablePage;
pub use timeline::joined_marks;
pub use version::{choose, MapNote};
pub use view::{exact_rocks, Camera, Grid, GridError, PieceId, PiecePlace, Screen};
pub use waiting::{Wait, Waiting};
pub use wanted::{Ask, Wanted};
