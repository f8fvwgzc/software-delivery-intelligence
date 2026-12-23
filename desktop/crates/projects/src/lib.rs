//! Projects: list, connect, overview, files, dependencies, documents.

mod code;
mod connect;
mod dependencies;
mod documents;
mod list;
mod overview;
mod panes;
mod project;

use gpui::{AnyView, App, AppContext as _, Window};
use sdi_ui::{ProjectTab, Route};

/// The view of a route of this crate.
pub fn open(route: &Route, window: &mut Window, cx: &mut App) -> Option<AnyView> {
    Some(match route {
        Route::Projects => cx.new(|cx| list::ProjectsView::new(window, cx)).into(),
        Route::Connect => cx.new(|cx| connect::ConnectView::new(window, cx)).into(),
        Route::Code { project, path } => cx
            .new(|cx| code::FilesView::new(project.clone(), path.clone(), window, cx))
            .into(),
        Route::Project { id, tab } => match tab {
            ProjectTab::Understanding => cx.new(|cx| overview::OverviewView::new(id.clone(), window, cx)).into(),
            ProjectTab::Dependencies => cx
                .new(|cx| dependencies::DependenciesView::new(id.clone(), window, cx))
                .into(),
            ProjectTab::Documents => cx
                .new(|cx| documents::DocumentsView::new(id.clone(), window, cx))
                .into(),
            _ => return None,
        },
        _ => return None,
    })
}
