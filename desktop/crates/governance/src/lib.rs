//! Settings, members, privacy, policies, secrets, audit, patterns, decisions, search.
//!
//! `Route::Registries` belongs to the settings too, but its screen is in `sdi-pipeline`, beside the
//! environments that use a registry.

mod audit;
mod data;
mod decisions;
mod members;
mod number;
mod patterns;
mod policies;
mod rows;
mod search;
mod secrets;
mod settings;

use gpui::{AnyView, App, AppContext as _, Window};
use sdi_client::models::Project;
use sdi_ui::{Family, Fetch, Route, app};

/// The view of a route of this crate.
pub fn open(route: &Route, window: &mut Window, cx: &mut App) -> Option<AnyView> {
    Some(match route {
        Route::Settings => cx.new(settings::SettingsView::new).into(),
        Route::Members => cx.new(|cx| members::MembersView::new(window, cx)).into(),
        Route::DataPrivacy => cx.new(data::DataView::new).into(),
        Route::Policies => cx.new(policies::PoliciesView::new).into(),
        Route::Secrets => cx.new(secrets::SecretsView::new).into(),
        Route::Audit => cx.new(audit::AuditView::new).into(),
        Route::Patterns => cx.new(|cx| patterns::PatternsView::new(window, cx)).into(),
        Route::Decisions => cx.new(decisions::DecisionsView::new).into(),
        Route::Search { query } => {
            let query = query.clone();
            cx.new(|cx| search::SearchView::new(query, window, cx)).into()
        }
        _ => return None,
    })
}

/// The workspace every call here names in its path.
fn workspace(cx: &App) -> String {
    app(cx).read(cx).client().workspace().unwrap_or_default()
}

/// The connected projects, for their names.
fn projects() -> Fetch<Vec<Project>> {
    Fetch::new("projects", |api| api.list_projects()).on([Family::Projects])
}
