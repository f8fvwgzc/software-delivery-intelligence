//! Home: what needs somebody, what happened, how the server is, and the trust documents.

mod activity;
mod overview;
mod queue;
mod system;
mod trust;

use gpui::{AnyView, App, AppContext as _, Window};
use sdi_ui::Route;

/// The view of a route of this crate.
pub fn open(route: &Route, _: &mut Window, cx: &mut App) -> Option<AnyView> {
    Some(match route {
        Route::Overview => cx.new(overview::OverviewView::new).into(),
        Route::Activity => cx.new(activity::ActivityView::new).into(),
        Route::System => cx.new(system::SystemView::new).into(),
        Route::Trust => cx.new(|_| trust::TrustView::default()).into(),
        _ => return None,
    })
}
