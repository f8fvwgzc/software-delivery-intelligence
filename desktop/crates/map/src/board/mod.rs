//! The board: a drawing one can move, enlarge and press. The map and the diagrams share it; they
//! hand it a [`Scene`] and hear what was pressed.

pub mod geometry;
mod light;
mod paint;
pub mod scene;
pub mod svg;
pub mod text;
mod view;
mod viewport;

pub use view::{Board, BoardEvent};
