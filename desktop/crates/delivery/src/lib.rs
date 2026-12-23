//! Proposals, executions, approvals.

mod approvals;

use gpui::{AnyView, App, AppContext as _, Window};
use sdi_ui::Route;

/// The view of a route of this crate.
pub fn open(route: &Route, window: &mut Window, cx: &mut App) -> Option<AnyView> {
    Some(match route {
        Route::Approvals => cx.new(|cx| approvals::ApprovalsView::new(window, cx)).into(),
        _ => return None,
    })
}
