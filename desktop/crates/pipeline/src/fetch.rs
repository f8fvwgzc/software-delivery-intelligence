//! How this crate asks for things: one place for the keys and for what makes an answer stale.

use std::time::Duration;

use chrono::{DateTime, Utc};
use gpui::{App, SharedString};
use sdi_client::models::{
    Application, DeliveryArtifacts, DeliveryPipeline, DeploymentRun, DeploymentsResponse, Execution, MaturityScore,
    Pattern, Pipeline, PipelineRunsResponse, Project, Registry, Release, SecretInfo,
};
use sdi_client::{
    ListApplicationsQuery, ListDeploymentRunsQuery, ListDeploymentsQuery, ListPipelineRunsQuery, ListReleasesQuery,
};
use sdi_ui::{Family, Fetch, app};

/// Releases and runs come in pages of this many.
pub const PAGE: i64 = 50;
/// Runs of the provider that the metrics are about.
pub const OBSERVED: i64 = 50;
/// The health of a stage is a live check that the server keeps for half a minute; no event tells of it.
const HEALTH: Duration = Duration::from_secs(60);

pub fn pipeline(project: &SharedString) -> Fetch<DeliveryPipeline> {
    let id = project.clone();
    Fetch::new(format!("pipeline/{id}"), move |api| api.get_pipeline(&id))
        .on([Family::Pipeline])
        .every(|_| Some(HEALTH))
}

pub fn releases_query(before: Option<DateTime<Utc>>) -> ListReleasesQuery {
    ListReleasesQuery {
        limit: Some(PAGE),
        before,
    }
}

pub fn releases(project: &SharedString) -> Fetch<Vec<Release>> {
    let id = project.clone();
    Fetch::new(format!("releases/{id}"), move |api| {
        api.list_releases(&id, &releases_query(None))
    })
    .on([Family::Pipeline])
}

pub fn release(id: &str) -> Fetch<Release> {
    let id = id.to_owned();
    Fetch::new(format!("release/{id}"), move |api| api.get_release(&id)).on([Family::Pipeline])
}

pub fn runs_query(limit: i64, before: Option<DateTime<Utc>>) -> ListDeploymentRunsQuery {
    ListDeploymentRunsQuery {
        limit: Some(limit),
        before,
        ..Default::default()
    }
}

/// The newest promotions and rollbacks of a project.
pub fn runs(project: &SharedString, limit: i64) -> Fetch<Vec<DeploymentRun>> {
    let id = project.clone();
    Fetch::new(format!("deployment-runs/{id}/{limit}"), move |api| {
        api.list_deployment_runs(&id, &runs_query(limit, None))
    })
    .on([Family::Pipeline])
}

/// The last promotions and rollbacks of one environment.
pub fn runs_of(project: &SharedString, environment: &str, limit: i64) -> Fetch<Vec<DeploymentRun>> {
    let id = project.clone();
    let query = ListDeploymentRunsQuery {
        environment_id: Some(environment.to_owned()),
        limit: Some(limit),
        ..Default::default()
    };
    Fetch::new(format!("deployment-runs/{id}/{environment}/{limit}"), move |api| {
        api.list_deployment_runs(&id, &query)
    })
    .on([Family::Pipeline])
}

pub fn run(id: &str) -> Fetch<DeploymentRun> {
    let id = id.to_owned();
    Fetch::new(format!("deployment-run/{id}"), move |api| api.get_deployment_run(&id)).on([Family::Pipeline])
}

pub fn execution(id: &str) -> Fetch<Execution> {
    let id = id.to_owned();
    Fetch::new(format!("execution/{id}"), move |api| api.get_execution(&id)).on([Family::Executions])
}

/// The projects as the sidebar has them: the repository of one costs no request of its own.
pub fn projects() -> Fetch<Vec<Project>> {
    Fetch::new("projects", |api| api.list_projects()).on([Family::Projects])
}

pub fn applications(project: &SharedString) -> Fetch<Vec<Application>> {
    let query = ListApplicationsQuery {
        project_id: Some(project.to_string()),
    };
    Fetch::new(format!("applications/{project}"), move |api| {
        api.list_applications(&query)
    })
    .on([Family::Gitops])
}

pub fn registries() -> Fetch<Vec<Registry>> {
    Fetch::new("registries", |api| api.list_registries())
}

/// Names and hints, never values. Admins only.
pub fn secrets(cx: &App) -> Fetch<Vec<SecretInfo>> {
    let workspace = app(cx).read(cx).client().workspace().unwrap_or_default();
    Fetch::new("secrets", move |api| api.list_secrets(&workspace))
}

pub fn artifacts(project: &SharedString) -> Fetch<DeliveryArtifacts> {
    let id = project.clone();
    Fetch::new(format!("delivery-artifacts/{id}"), move |api| {
        api.delivery_artifacts(&id)
    })
}

pub fn maturity(project: &SharedString) -> Fetch<MaturityScore> {
    let id = project.clone();
    Fetch::new(format!("maturity/{id}"), move |api| api.get_maturity(&id)).on([Family::Scans])
}

pub fn patterns() -> Fetch<Vec<Pattern>> {
    Fetch::new("patterns", |api| api.list_patterns(&Default::default())).on([Family::Patterns])
}

/// Workflow definitions found in the repository.
pub fn workflows(project: &SharedString) -> Fetch<Vec<Pipeline>> {
    let id = project.clone();
    Fetch::new(format!("workflows/{id}"), move |api| api.list_pipelines(&id)).on([Family::Scans])
}

/// `refresh` makes the server read them from the provider first.
pub fn builds_query(refresh: bool) -> ListPipelineRunsQuery {
    ListPipelineRunsQuery {
        refresh: refresh.then_some(true),
        limit: Some(OBSERVED),
    }
}

pub fn builds(project: &SharedString) -> Fetch<PipelineRunsResponse> {
    let id = project.clone();
    Fetch::new(format!("builds/{id}"), move |api| {
        api.list_pipeline_runs(&id, &builds_query(false))
    })
    .on([Family::Scans])
}

pub fn deployments_query(refresh: bool) -> ListDeploymentsQuery {
    ListDeploymentsQuery {
        refresh: refresh.then_some(true),
        limit: Some(OBSERVED),
    }
}

/// Deployments the provider tells of, whoever made them.
pub fn deployments(project: &SharedString) -> Fetch<DeploymentsResponse> {
    let id = project.clone();
    Fetch::new(format!("deployments/{id}"), move |api| {
        api.list_deployments(&id, &deployments_query(false))
    })
    .on([Family::Scans])
}
