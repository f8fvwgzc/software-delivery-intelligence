//! Reviews, pull requests, security.

mod looks;
mod pulls;
mod review;
mod reviews;
mod security;

use gpui::{AnyView, App, AppContext as _, Window};
use sdi_ui::{ProjectTab, Route};

/// The view of a route of this crate.
pub fn open(route: &Route, window: &mut Window, cx: &mut App) -> Option<AnyView> {
    Some(match route {
        Route::Reviews { project } => cx.new(|cx| reviews::ReviewsView::new(project.clone(), cx)).into(),
        Route::Review { id } => cx.new(|cx| review::ReviewView::new(id.clone(), window, cx)).into(),
        Route::Project {
            id,
            tab: ProjectTab::PullRequests,
        } => cx.new(|cx| pulls::PullsView::new(id.clone(), cx)).into(),
        Route::Project {
            id,
            tab: ProjectTab::Security,
        } => cx.new(|cx| security::SecurityView::new(id.clone(), window, cx)).into(),
        _ => return None,
    })
}
