//! Settings, members, privacy, policies, secrets, audit, patterns, decisions, search.

use gpui::{AnyView, App, Window};
use sdi_ui::Route;

/// The view of a route of this crate.
pub fn open(route: &Route, _window: &mut Window, _cx: &mut App) -> Option<AnyView> {
    let _ = route;
    None
}
