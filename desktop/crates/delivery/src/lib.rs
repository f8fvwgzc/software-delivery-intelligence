//! Proposals, executions, approvals.

mod approvals;
mod execution;
mod executions;
mod pages;
mod proposal;
mod proposals;
mod states;
mod ways;

use gpui::{AnyView, App, AppContext as _, Window};
use sdi_ui::{ProjectTab, Route};

/// The view of a route of this crate.
pub fn open(route: &Route, window: &mut Window, cx: &mut App) -> Option<AnyView> {
    Some(match route {
        Route::Approvals => cx.new(|cx| approvals::ApprovalsView::new(window, cx)).into(),
        Route::Proposals => cx.new(|cx| proposals::ProposalsView::new(None, window, cx)).into(),
        Route::Project {
            id,
            tab: ProjectTab::Proposals,
        } => cx
            .new(|cx| proposals::ProposalsView::new(Some(id.clone()), window, cx))
            .into(),
        Route::Proposal { id } => cx.new(|cx| proposal::ProposalView::new(id.clone(), window, cx)).into(),
        Route::Executions => cx.new(|cx| executions::ExecutionsView::new(None, window, cx)).into(),
        Route::Project {
            id,
            tab: ProjectTab::Executions,
        } => cx
            .new(|cx| executions::ExecutionsView::new(Some(id.clone()), window, cx))
            .into(),
        Route::Execution { id } => cx
            .new(|cx| execution::ExecutionView::new(id.clone(), window, cx))
            .into(),
        _ => return None,
    })
}
