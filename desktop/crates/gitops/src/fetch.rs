//! What the screens here ask the server for. A key names the same answer everywhere in the app.

use gpui::App;
use sdi_client::ListApplicationsQuery;
use sdi_client::models::{
    Application, ApplicationDiff, Cluster, Execution, HistoryEntry, Manifests, Project, SecretInfo,
};
use sdi_ui::{Family, Fetch, app};

/// Entries of the history that the service keeps.
pub const KEPT: usize = 50;

/// One project's applications, without their resources and with their first condition only.
pub fn applications(project: &str) -> Fetch<Vec<Application>> {
    let query = ListApplicationsQuery {
        project_id: Some(project.to_owned()),
    };
    Fetch::new(format!("applications/{project}"), move |api| {
        api.list_applications(&query)
    })
    .on([Family::Gitops])
}

/// One application with every resource and every condition.
pub fn application(id: &str) -> Fetch<Application> {
    let id = id.to_owned();
    Fetch::new(format!("application/{id}"), move |api| api.get_application(&id)).on([Family::Gitops])
}

/// Its syncs, newest first; dry runs are not among them.
pub fn history(id: &str) -> Fetch<Vec<HistoryEntry>> {
    let id = id.to_owned();
    Fetch::new(format!("application/{id}/history"), move |api| {
        api.list_history(&id, &Default::default())
    })
    .on([Family::Gitops])
}

/// How every resource differs. The service renders and reads the cluster for it, so it is asked for
/// when somebody opens a resource, not before.
pub fn diff(id: &str) -> Fetch<ApplicationDiff> {
    let of = id.to_owned();
    Fetch::new(format!("application/{id}/diff"), move |api| api.diff_application(&of))
        .on([Family::GitopsRender])
        .about(id.to_owned())
}

/// What Git says, rendered. Asked for when its tab is opened.
pub fn manifests(id: &str) -> Fetch<Manifests> {
    let of = id.to_owned();
    Fetch::new(format!("application/{id}/manifests"), move |api| {
        api.get_manifests(&of, &Default::default())
    })
    .on([Family::GitopsRender])
    .about(id.to_owned())
}

/// What a sync or a rollback that was asked for runs as.
pub fn execution(id: &str) -> Fetch<Execution> {
    let of = id.to_owned();
    Fetch::new(format!("execution/{id}"), move |api| api.get_execution(&of)).on([Family::Executions])
}

/// Every cluster. An application that comes or goes moves the number of those that use it.
pub fn clusters() -> Fetch<Vec<Cluster>> {
    Fetch::new("clusters", |api| api.list_clusters()).on([Family::Gitops])
}

pub fn projects() -> Fetch<Vec<Project>> {
    Fetch::new("projects", |api| api.list_projects()).on([Family::Projects])
}

/// Names and hints of the workspace's secrets, for admins. No call returns a value.
pub fn secrets(cx: &App) -> Fetch<Vec<SecretInfo>> {
    let workspace = app(cx).read(cx).client().workspace().unwrap_or_default();
    Fetch::new("secrets", move |api| api.list_secrets(&workspace))
}
