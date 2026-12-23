//! Lays a diagram out from top to bottom: groups under each other in the order work flows through
//! them, the things of a group in short rows, wires in the free space between the rows. It grows
//! down, never sideways, so names stay readable.

mod bands;
mod corridors;
mod wires;

pub use bands::{Link, Member, PAD, PAD_TOP, bands};
pub use wires::route;
