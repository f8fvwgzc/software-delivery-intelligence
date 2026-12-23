//! What every screen of the desktop app is made of. DESIGN.md says how a screen is written.

mod code_theme;
pub mod icons;
pub mod live;
pub mod parts;
pub mod people;
pub mod prefs;
pub mod query;
pub mod refusal;
pub mod route;
pub mod secret;
pub mod state;
pub mod status;
pub mod theme;
pub mod toast;
pub mod words;

pub use live::Family;
pub use query::{Fetch, Query, Work, Working};
pub use route::{Menu, ProjectTab, Route};
pub use state::{AppState, SessionStore, api, app, can, go, go_instead, needs, touch};
