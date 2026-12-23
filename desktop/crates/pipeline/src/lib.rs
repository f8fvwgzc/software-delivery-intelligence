//! Continuous delivery: pipeline, releases, registries, delivery metrics.

mod board;
mod environment;
mod fetch;
mod labels;
mod metrics;
mod paged;
mod refusal;
mod registries;
mod release;
mod run;
mod secret;
mod setup;
mod sheet;

use gpui::{AnyView, App, AppContext as _, Window};
use sdi_ui::{ProjectTab, Route};

/// The view of a route of this crate.
pub fn open(route: &Route, window: &mut Window, cx: &mut App) -> Option<AnyView> {
    Some(match route {
        Route::Project {
            id,
            tab: ProjectTab::Pipeline,
        } => cx.new(|cx| board::Board::new(id.clone(), window, cx)).into(),
        Route::Project {
            id,
            tab: ProjectTab::Delivery,
        } => cx.new(|cx| metrics::Metrics::new(id.clone(), window, cx)).into(),
        Route::Registries => cx.new(|cx| registries::Registries::new(window, cx)).into(),
        _ => return None,
    })
}
