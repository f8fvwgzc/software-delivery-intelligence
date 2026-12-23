//! The map of a project and its diagrams.

mod board;
mod diagrams;
mod graph;
mod layout;
mod side;

use gpui::{AnyView, App, AppContext as _, Window};
use sdi_ui::{ProjectTab, Route};

pub fn open(route: &Route, window: &mut Window, cx: &mut App) -> Option<AnyView> {
    Some(match route {
        Route::Project {
            id,
            tab: ProjectTab::Architecture,
        } => cx.new(|cx| graph::MapView::new(id.clone(), window, cx)).into(),
        Route::Project {
            id,
            tab: ProjectTab::Diagrams,
        } => cx.new(|cx| diagrams::DiagramsView::new(id.clone(), window, cx)).into(),
        Route::Diagram { project, id } => cx
            .new(|cx| diagrams::DiagramView::new(project.clone(), id.clone(), window, cx))
            .into(),
        _ => return None,
    })
}
