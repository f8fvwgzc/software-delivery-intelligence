//! What a change in the workspace makes stale (CONTRACT.md §8, "Live events"). Pure, so the mapping
//! is read and tested without a stream.
//!
//! Two lanes. Most answers come from the services' own stores: every event of their entity refreshes
//! them, at most four times a second. Four answers the server has to go and get, from GitHub or a
//! cluster: only an event that can change them reaches them, for its own project or application, and
//! at most once a second.

use gpui::SharedString;
use sdi_client::models::PlatformEvent;

/// A kind of answer. A [`crate::Query`] names those it is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Family {
    Projects,
    Scans,
    Proposals,
    Decisions,
    Documents,
    Executions,
    Approvals,
    Patterns,
    Diagrams,
    Reviews,
    PullRequests,
    Activity,
    /// Environments, releases, deployment runs.
    Pipeline,
    /// Applications, clusters, their history.
    Gitops,
    /// Gated: read from GitHub on every request.
    MergeReadiness,
    /// Gated: computed per project.
    Security,
    /// Gated: an application's diff and rendered manifests.
    GitopsRender,
}

impl Family {
    /// Everything an event of the stream can touch in the fast lane.
    pub const FAST: [Family; 14] = [
        Self::Projects,
        Self::Scans,
        Self::Proposals,
        Self::Decisions,
        Self::Documents,
        Self::Executions,
        Self::Approvals,
        Self::Patterns,
        Self::Diagrams,
        Self::Reviews,
        Self::PullRequests,
        Self::Activity,
        Self::Pipeline,
        Self::Gitops,
    ];
    pub const GATED: [Family; 3] = [Self::MergeReadiness, Self::Security, Self::GitopsRender];

    pub fn is_gated(self) -> bool {
        Self::GATED.contains(&self)
    }
}

/// A family that is stale, of one project or application or of all.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Stale {
    pub family: Family,
    pub scope: Option<SharedString>,
}

impl Stale {
    pub fn all(family: Family) -> Self {
        Self { family, scope: None }
    }

    fn of(family: Family, scope: Option<&str>) -> Self {
        Self {
            family,
            scope: scope.filter(|s| !s.is_empty()).map(|s| s.to_owned().into()),
        }
    }

    /// Whether an answer of `family` about `scope` is touched: no scope on either side means all.
    pub fn touches(&self, family: Family, scope: Option<&SharedString>) -> bool {
        self.family == family && (self.scope.is_none() || scope.is_none() || self.scope.as_ref() == scope)
    }
}

/// What one event makes stale.
pub fn stale_after(event: &PlatformEvent) -> Vec<Stale> {
    use Family::*;
    let fast: &[Family] = match event.entity.as_str() {
        "project" | "scan" => &[Projects, Scans],
        "proposal" | "decision" | "document" => &[Proposals, Decisions, Documents],
        "execution" | "approval" => &[Executions, Approvals],
        "pattern" => &[Patterns],
        "diagram" => &[Diagrams],
        "review" => &[Reviews, PullRequests, Activity],
        "finding" => &[Reviews, Activity],
        "deployment" | "release" | "environment" => &[Pipeline],
        "application" => &[Gitops],
        _ => &[],
    };
    let project = event.project_id.as_deref();
    let status = event.status.as_str();
    let mut stale: Vec<Stale> = fast.iter().copied().map(Stale::all).collect();
    match event.entity.as_str() {
        // Its start and its end move the merge gate, the steps between do not.
        "review" if event.action == "created" || !matches!(status, "context" | "analyzing") => {
            stale.push(Stale::of(MergeReadiness, project));
        }
        // A verdict can lift "findings undecided"; a drafted fix leaves it where it was.
        "finding" if status != "pending" => stale.push(Stale::of(MergeReadiness, project)),
        // A fix commit moves the head, a merge closes the pull request, Dependabot changes settings.
        "execution" if event.action == "created" || matches!(status, "succeeded" | "failed" | "cancelled") => {
            stale.push(Stale::of(MergeReadiness, project));
            stale.push(Stale::of(Security, project));
            stale.push(Stale::all(Reviews));
        }
        // An operation's progress changes neither the diff nor the manifests: they are read at its end.
        "application" if event.action != "progress" => {
            stale.push(Stale::of(GitopsRender, Some(&event.entity_id)));
        }
        _ => {}
    }
    stale
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(entity: &str, action: &str, status: &str) -> PlatformEvent {
        PlatformEvent {
            entity: entity.into(),
            entity_id: "e1".into(),
            action: action.into(),
            status: status.into(),
            project_id: Some("p1".into()),
            ..Default::default()
        }
    }

    fn families(event: &PlatformEvent) -> Vec<Family> {
        stale_after(event).into_iter().map(|s| s.family).collect()
    }

    #[test]
    fn a_step_of_an_execution_asks_github_nothing() {
        assert_eq!(
            families(&event("execution", "progress", "executing")),
            [Family::Executions, Family::Approvals]
        );
        let ended = families(&event("execution", "updated", "succeeded"));
        assert!(ended.contains(&Family::MergeReadiness) && ended.contains(&Family::Security));
    }

    #[test]
    fn a_gated_answer_is_stale_for_its_own_scope_only() {
        let stale = stale_after(&event("review", "updated", "ready"));
        let readiness = stale.iter().find(|s| s.family == Family::MergeReadiness).unwrap();
        assert!(readiness.touches(Family::MergeReadiness, Some(&"p1".into())));
        assert!(!readiness.touches(Family::MergeReadiness, Some(&"p2".into())));
        assert!(readiness.touches(Family::MergeReadiness, None));
    }

    #[test]
    fn an_application_syncing_five_hundred_resources_is_rendered_once() {
        assert_eq!(families(&event("application", "progress", "running")), [Family::Gitops]);
        assert!(families(&event("application", "updated", "synced")).contains(&Family::GitopsRender));
    }

    #[test]
    fn an_entity_of_a_newer_server_is_no_news() {
        assert!(stale_after(&event("hologram", "created", "")).is_empty());
    }
}
