//! GitOps: the applications of a project, one application, and the clusters they go to.

mod application;
mod applications;
mod clusters;
mod editor;
mod fetch;
mod labels;
mod refusal;
mod source;

use gpui::{AnyView, App, AppContext as _, Window};
use sdi_ui::{ProjectTab, Route};

/// The view of a route of this crate.
pub fn open(route: &Route, window: &mut Window, cx: &mut App) -> Option<AnyView> {
    Some(match route {
        Route::Project {
            id,
            tab: ProjectTab::Applications,
        } => cx
            .new(|cx| applications::ApplicationsView::new(id.clone(), window, cx))
            .into(),
        Route::Application { project, id } => cx
            .new(|cx| application::ApplicationView::new(project.clone(), id.clone(), window, cx))
            .into(),
        Route::Clusters => cx.new(clusters::ClustersView::new).into(),
        _ => return None,
    })
}
