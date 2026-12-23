// Written by sdi-client-codegen from contracts/openapi.json. Do not edit: run scripts/api-contract.sh.
use chrono::{DateTime, Utc};

use crate::http::{Client, Query, Result, seg};
use crate::models::*;

/// What [`Client::list_activity`] can be asked for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ListActivityQuery {
    /// Only activity of this project. Empty lists every project.
    pub project_id: Option<String>,
    /// Cursor: entries strictly before this time.
    pub before: Option<DateTime<Utc>>,
    /// Page size, newest first (default 50, max 200).
    pub limit: Option<i64>,
}

impl ListActivityQuery {
    fn pairs(&self) -> Query {
        Query::none()
            .with("projectId", self.project_id.as_ref())
            .with("before", self.before.as_ref())
            .with("limit", self.limit.as_ref())
    }
}

/// What [`Client::list_applications`] can be asked for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ListApplicationsQuery {
    /// Only this project's; omitted lists every project's.
    pub project_id: Option<String>,
}

impl ListApplicationsQuery {
    fn pairs(&self) -> Query {
        Query::none().with("projectId", self.project_id.as_ref())
    }
}

/// What [`Client::delete_application`] can be asked for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DeleteApplicationQuery {
    /// Also delete the resources it manages from the cluster. Default false: they stay, unmanaged.
    pub cascade: Option<bool>,
}

impl DeleteApplicationQuery {
    fn pairs(&self) -> Query {
        Query::none().with("cascade", self.cascade.as_ref())
    }
}

/// What [`Client::list_history`] can be asked for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ListHistoryQuery {
    /// Entries, newest first; omitted answers all that are kept (the last 50).
    pub limit: Option<i64>,
}

impl ListHistoryQuery {
    fn pairs(&self) -> Query {
        Query::none().with("limit", self.limit.as_ref())
    }
}

/// What [`Client::get_manifests`] can be asked for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GetManifestsQuery {
    /// Branch, tag or SHA to render; omitted renders the source's revision.
    pub revision: Option<String>,
}

impl GetManifestsQuery {
    fn pairs(&self) -> Query {
        Query::none().with("revision", self.revision.as_ref())
    }
}

/// What [`Client::list_approvals`] can be asked for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ListApprovalsQuery {
    /// Only approvals in this status. Empty lists every status.
    pub status: Option<ApprovalStatus>,
    /// Only approvals of this execution.
    pub execution_id: Option<String>,
}

impl ListApprovalsQuery {
    fn pairs(&self) -> Query {
        Query::none()
            .with("status", self.status.as_ref())
            .with("executionId", self.execution_id.as_ref())
    }
}

/// What [`Client::list_decisions`] can be asked for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ListDecisionsQuery {
    /// Only decisions of this project. Empty lists every decision.
    pub project_id: Option<String>,
    /// Also return superseded decisions.
    pub include_superseded: Option<bool>,
}

impl ListDecisionsQuery {
    fn pairs(&self) -> Query {
        Query::none()
            .with("projectId", self.project_id.as_ref())
            .with("includeSuperseded", self.include_superseded.as_ref())
    }
}

/// What [`Client::delivery_stats`] can be asked for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DeliveryStatsQuery {
    /// Only this project. Empty aggregates every project.
    pub project_id: Option<String>,
}

impl DeliveryStatsQuery {
    fn pairs(&self) -> Query {
        Query::none().with("projectId", self.project_id.as_ref())
    }
}

/// What [`Client::list_executions`] can be asked for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ListExecutionsQuery {
    /// Only executions of this project. Empty lists every project.
    pub project_id: Option<String>,
    /// Page size, newest first (default 50).
    pub limit: Option<i64>,
    /// Cursor: executions updated strictly before this time.
    pub before: Option<DateTime<Utc>>,
}

impl ListExecutionsQuery {
    fn pairs(&self) -> Query {
        Query::none()
            .with("projectId", self.project_id.as_ref())
            .with("limit", self.limit.as_ref())
            .with("before", self.before.as_ref())
    }
}

/// What [`Client::list_events`] can be asked for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ListEventsQuery {
    /// Only events with a greater sequence number.
    pub after_seq: Option<i64>,
    /// Maximum number of events. 0 uses the service default.
    pub limit: Option<i64>,
}

impl ListEventsQuery {
    fn pairs(&self) -> Query {
        Query::none()
            .with("afterSeq", self.after_seq.as_ref())
            .with("limit", self.limit.as_ref())
    }
}

/// What [`Client::list_repos`] can be asked for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ListReposQuery {
    /// Case-insensitive filter on the repository name. Empty lists everything.
    pub query: Option<String>,
}

impl ListReposQuery {
    fn pairs(&self) -> Query {
        Query::none().with("query", self.query.as_ref())
    }
}

/// What [`Client::search_knowledge`] can be asked for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SearchKnowledgeQuery {
    /// Free-text query.
    pub q: String,
    /// Restrict to one project. Empty searches every project.
    pub project_id: Option<String>,
    /// Comma-separated knowledge kinds, e.g. `code,pattern`.
    pub kinds: Option<String>,
    /// Maximum hits. 0 uses the service default.
    pub limit: Option<i64>,
}

impl SearchKnowledgeQuery {
    fn pairs(&self) -> Query {
        Query::none()
            .with("q", Some(&self.q))
            .with("projectId", self.project_id.as_ref())
            .with("kinds", self.kinds.as_ref())
            .with("limit", self.limit.as_ref())
    }
}

/// What [`Client::list_patterns`] can be asked for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ListPatternsQuery {
    /// Only this category. Empty returns every category.
    pub category: Option<String>,
    /// Also return deprecated patterns.
    pub include_deprecated: Option<bool>,
}

impl ListPatternsQuery {
    fn pairs(&self) -> Query {
        Query::none()
            .with("category", self.category.as_ref())
            .with("includeDeprecated", self.include_deprecated.as_ref())
    }
}

/// What [`Client::resolve_people`] can be asked for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ResolvePeopleQuery {
    /// Comma-separated user ids (at most 100), as rows carry them in
    /// `startedBy`, `createdBy`, `decidedBy` and `requestedBy`.
    pub ids: String,
}

impl ResolvePeopleQuery {
    fn pairs(&self) -> Query {
        Query::none().with("ids", Some(&self.ids))
    }
}

/// What [`Client::list_deployment_runs`] can be asked for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ListDeploymentRunsQuery {
    /// Only runs of this environment.
    pub environment_id: Option<String>,
    /// Page size, newest first (default 50, max 200).
    pub limit: Option<i64>,
    /// Cursor: runs started strictly before this time.
    pub before: Option<DateTime<Utc>>,
}

impl ListDeploymentRunsQuery {
    fn pairs(&self) -> Query {
        Query::none()
            .with("environmentId", self.environment_id.as_ref())
            .with("limit", self.limit.as_ref())
            .with("before", self.before.as_ref())
    }
}

/// What [`Client::list_deployments`] can be asked for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ListDeploymentsQuery {
    /// Re-sync from the provider before answering.
    pub refresh: Option<bool>,
    /// Maximum number of items, newest first. 0 uses the service default.
    pub limit: Option<i64>,
}

impl ListDeploymentsQuery {
    fn pairs(&self) -> Query {
        Query::none()
            .with("refresh", self.refresh.as_ref())
            .with("limit", self.limit.as_ref())
    }
}

/// What [`Client::list_diagrams`] can be asked for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ListDiagramsQuery {
    /// Page size, newest first (default 50, max 200).
    pub limit: Option<i64>,
    /// Cursor: items created strictly before this time.
    pub before: Option<DateTime<Utc>>,
}

impl ListDiagramsQuery {
    fn pairs(&self) -> Query {
        Query::none()
            .with("limit", self.limit.as_ref())
            .with("before", self.before.as_ref())
    }
}

/// What [`Client::list_documents`] can be asked for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ListDocumentsQuery {
    /// Page size, newest first (default 50, max 200).
    pub limit: Option<i64>,
    /// Cursor: items created strictly before this time.
    pub before: Option<DateTime<Utc>>,
}

impl ListDocumentsQuery {
    fn pairs(&self) -> Query {
        Query::none()
            .with("limit", self.limit.as_ref())
            .with("before", self.before.as_ref())
    }
}

/// What [`Client::list_facts`] can be asked for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ListFactsQuery {
    /// Only facts of this kind.
    pub kind: Option<FactKind>,
    /// Only facts of this category.
    pub category: Option<FactCategory>,
}

impl ListFactsQuery {
    fn pairs(&self) -> Query {
        Query::none()
            .with("kind", self.kind.as_ref())
            .with("category", self.category.as_ref())
    }
}

/// What [`Client::get_repo_file`] can be asked for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GetRepoFileQuery {
    /// Repository-relative path of the file, e.g. `src/main.rs`.
    pub path: String,
}

impl GetRepoFileQuery {
    fn pairs(&self) -> Query {
        Query::none().with("path", Some(&self.path))
    }
}

/// What [`Client::get_graph`] can be asked for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GetGraphQuery {
    /// Also return edges that are no longer valid.
    pub include_history: Option<bool>,
}

impl GetGraphQuery {
    fn pairs(&self) -> Query {
        Query::none().with("includeHistory", self.include_history.as_ref())
    }
}

/// What [`Client::list_pipeline_runs`] can be asked for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ListPipelineRunsQuery {
    /// Re-sync from the provider before answering.
    pub refresh: Option<bool>,
    /// Maximum number of items, newest first. 0 uses the service default.
    pub limit: Option<i64>,
}

impl ListPipelineRunsQuery {
    fn pairs(&self) -> Query {
        Query::none()
            .with("refresh", self.refresh.as_ref())
            .with("limit", self.limit.as_ref())
    }
}

/// What [`Client::list_pull_requests`] can be asked for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ListPullRequestsQuery {
    /// `open` (default), `closed` or `all`.
    pub state: Option<String>,
    /// Re-sync from GitHub before answering.
    pub refresh: Option<bool>,
    /// Page size, most recently updated first (default 50, max 200).
    pub limit: Option<i64>,
}

impl ListPullRequestsQuery {
    fn pairs(&self) -> Query {
        Query::none()
            .with("state", self.state.as_ref())
            .with("refresh", self.refresh.as_ref())
            .with("limit", self.limit.as_ref())
    }
}

/// What [`Client::list_questions`] can be asked for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ListQuestionsQuery {
    /// Only unanswered questions.
    pub only_open: Option<bool>,
}

impl ListQuestionsQuery {
    fn pairs(&self) -> Query {
        Query::none().with("onlyOpen", self.only_open.as_ref())
    }
}

/// What [`Client::list_releases`] can be asked for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ListReleasesQuery {
    /// Page size, newest first (default 50, max 200).
    pub limit: Option<i64>,
    /// Cursor: releases created strictly before this time.
    pub before: Option<DateTime<Utc>>,
}

impl ListReleasesQuery {
    fn pairs(&self) -> Query {
        Query::none()
            .with("limit", self.limit.as_ref())
            .with("before", self.before.as_ref())
    }
}

/// What [`Client::list_scans`] can be asked for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ListScansQuery {
    /// Maximum number of scans, newest first. 0 uses the service default.
    pub limit: Option<i64>,
}

impl ListScansQuery {
    fn pairs(&self) -> Query {
        Query::none().with("limit", self.limit.as_ref())
    }
}

/// What [`Client::security_overview`] can be asked for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SecurityOverviewQuery {
    /// Ask GitHub (and OSV) again instead of answering from the 5-minute cache.
    pub refresh: Option<bool>,
}

impl SecurityOverviewQuery {
    fn pairs(&self) -> Query {
        Query::none().with("refresh", self.refresh.as_ref())
    }
}

/// What [`Client::list_similar_projects`] can be asked for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ListSimilarProjectsQuery {
    /// Maximum number of projects. 0 uses the service default.
    pub limit: Option<i64>,
}

impl ListSimilarProjectsQuery {
    fn pairs(&self) -> Query {
        Query::none().with("limit", self.limit.as_ref())
    }
}

/// What [`Client::list_proposals`] can be asked for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ListProposalsQuery {
    /// Only proposals of this project. Empty lists every project.
    pub project_id: Option<String>,
    /// Page size, newest first (default 50, max 200).
    pub limit: Option<i64>,
    /// Cursor: proposals created strictly before this time.
    pub before: Option<DateTime<Utc>>,
}

impl ListProposalsQuery {
    fn pairs(&self) -> Query {
        Query::none()
            .with("projectId", self.project_id.as_ref())
            .with("limit", self.limit.as_ref())
            .with("before", self.before.as_ref())
    }
}

/// What [`Client::list_reviews`] can be asked for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ListReviewsQuery {
    /// Only reviews of this project. Empty lists every project.
    pub project_id: Option<String>,
    /// Page size, newest first (default 50, max 200).
    pub limit: Option<i64>,
}

impl ListReviewsQuery {
    fn pairs(&self) -> Query {
        Query::none()
            .with("projectId", self.project_id.as_ref())
            .with("limit", self.limit.as_ref())
    }
}

/// What [`Client::list_audit`] can be asked for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ListAuditQuery {
    /// Only actions starting with this, e.g. `execution.`.
    pub action_prefix: Option<String>,
    /// Cursor: entries strictly before this time.
    pub before: Option<DateTime<Utc>>,
    /// Page size (default 100, max 1000).
    pub limit: Option<i64>,
}

impl ListAuditQuery {
    fn pairs(&self) -> Query {
        Query::none()
            .with("actionPrefix", self.action_prefix.as_ref())
            .with("before", self.before.as_ref())
            .with("limit", self.limit.as_ref())
    }
}

impl Client {
    /// `GET /activity`
    /// The review activity log, newest first. Page with `before`.
    pub fn list_activity(&self, query: &ListActivityQuery) -> Result<Vec<ReviewActivity>> {
        self.send("GET", "/activity", query.pairs(), None::<&()>)
    }

    /// `GET /applications`
    /// Applications, optionally of one project: summaries with their sync and
    /// health status, revision and first condition, without resources.
    pub fn list_applications(&self, query: &ListApplicationsQuery) -> Result<Vec<Application>> {
        self.send("GET", "/applications", query.pairs(), None::<&()>)
    }

    /// `POST /applications`
    /// Declares an application (admin): a path in a repository, a cluster and
    /// a namespace. Turning `syncPolicy.automated` on lets the service sync it
    /// without an execution.
    pub fn create_application(&self, body: &UpsertApplicationRequest) -> Result<Application> {
        self.send("POST", "/applications", Query::none(), Some(body))
    }

    /// `GET /applications/{id}`
    /// One application with the resources it manages, each with its sync and
    /// health status, and its conditions.
    pub fn get_application(&self, id: &str) -> Result<Application> {
        self.send(
            "GET",
            &format!("/applications/{id}", id = seg(id)),
            Query::none(),
            None::<&()>,
        )
    }

    /// `PUT /applications/{id}`
    /// Replaces an application's settings (admin).
    pub fn update_application(&self, id: &str, body: &UpsertApplicationRequest) -> Result<Application> {
        self.send(
            "PUT",
            &format!("/applications/{id}", id = seg(id)),
            Query::none(),
            Some(body),
        )
    }

    /// `DELETE /applications/{id}`
    /// Deletes an application (admin). With `cascade=true` the resources it
    /// manages are deleted from the cluster too; without, they stay unmanaged.
    pub fn delete_application(&self, id: &str, query: &DeleteApplicationQuery) -> Result<DeletedApplication> {
        self.send(
            "DELETE",
            &format!("/applications/{id}", id = seg(id)),
            query.pairs(),
            None::<&()>,
        )
    }

    /// `GET /applications/{id}/diff`
    /// Per resource, how the cluster differs from the desired state: a unified
    /// diff and both sides as normalised YAML, `Secret` values masked.
    pub fn diff_application(&self, id: &str) -> Result<ApplicationDiff> {
        self.send(
            "GET",
            &format!("/applications/{id}/diff", id = seg(id)),
            Query::none(),
            None::<&()>,
        )
    }

    /// `GET /applications/{id}/history`
    /// The application's syncs, newest first (dry runs are not kept).
    pub fn list_history(&self, id: &str, query: &ListHistoryQuery) -> Result<Vec<HistoryEntry>> {
        self.send(
            "GET",
            &format!("/applications/{id}/history", id = seg(id)),
            query.pairs(),
            None::<&()>,
        )
    }

    /// `GET /applications/{id}/manifests`
    /// The desired state as rendered, one YAML document per resource, with
    /// every `Secret` value masked.
    pub fn get_manifests(&self, id: &str, query: &GetManifestsQuery) -> Result<Manifests> {
        self.send(
            "GET",
            &format!("/applications/{id}/manifests", id = seg(id)),
            query.pairs(),
            None::<&()>,
        )
    }

    /// `POST /applications/{id}/refresh`
    /// Renders and compares now instead of waiting for the next reconcile
    /// (member). `hard` renders again even when the commit did not change. The
    /// body may be left out.
    pub fn refresh_application(&self, id: &str, body: &RefreshApplicationRequest) -> Result<Application> {
        self.send(
            "POST",
            &format!("/applications/{id}/refresh", id = seg(id)),
            Query::none(),
            Some(body),
        )
    }

    /// `POST /applications/{id}/rollback`
    /// Asks for the application to be rolled back to a history entry
    /// (approver): creates and starts an execution that previews, syncs that
    /// entry's source again (waiting for its approval and a timed
    /// `cluster:write` grant) and waits for the application to be healthy. 404
    /// when the application or the entry does not exist.
    pub fn rollback_application(&self, id: &str, body: &RollbackApplicationRequest) -> Result<OperationStarted> {
        self.send(
            "POST",
            &format!("/applications/{id}/rollback", id = seg(id)),
            Query::none(),
            Some(body),
        )
    }

    /// `POST /applications/{id}/sync`
    /// Asks for the application to be synced (approver): creates and starts an
    /// execution that previews the change, syncs (waiting for its approval and
    /// a timed `cluster:write` grant) and waits for the application to be
    /// healthy. With `dryRun` the execution only previews. The body may be left
    /// out. 404 when the application does not exist.
    pub fn sync_application(&self, id: &str, body: &SyncApplicationRequest) -> Result<OperationStarted> {
        self.send(
            "POST",
            &format!("/applications/{id}/sync", id = seg(id)),
            Query::none(),
            Some(body),
        )
    }

    /// `GET /approvals`
    /// Approvals, optionally filtered by status and execution.
    pub fn list_approvals(&self, query: &ListApprovalsQuery) -> Result<Vec<Approval>> {
        self.send("GET", "/approvals", query.pairs(), None::<&()>)
    }

    /// `POST /approvals/{id}/decide`
    /// Approves or rejects a pending approval.
    pub fn decide_approval(&self, id: &str, body: &DecideApprovalRequest) -> Result<Approval> {
        self.send(
            "POST",
            &format!("/approvals/{id}/decide", id = seg(id)),
            Query::none(),
            Some(body),
        )
    }

    /// `POST /auth/desktop/token`
    /// Redeems the code of `GET /auth/desktop` for the app's own session. The
    /// browser's session ends with it; a code works once, for two minutes.
    pub fn redeem_desktop_code(&self, body: &RedeemDesktopCodeRequest) -> Result<DesktopSession> {
        self.send("POST", "/auth/desktop/token", Query::none(), Some(body))
    }

    /// `POST /auth/logout`
    /// Revokes the session and clears the cookie.
    pub fn logout(&self) -> Result<()> {
        self.send("POST", "/auth/logout", Query::none(), None::<&()>)
    }

    /// `GET /auth/me`
    /// The signed-in user and their workspaces, or 401.
    pub fn me(&self) -> Result<Me> {
        self.send("GET", "/auth/me", Query::none(), None::<&()>)
    }

    /// `GET /clusters`
    /// The workspace's clusters with the status of their last check.
    pub fn list_clusters(&self) -> Result<Vec<Cluster>> {
        self.send("GET", "/clusters", Query::none(), None::<&()>)
    }

    /// `POST /clusters`
    /// Adds a cluster (admin). The kubeconfig is a workspace secret named by
    /// `kubeconfigSecret`. The cluster is reached once: a bad kubeconfig or an
    /// unreachable API server is saved anyway and said in `status` / `message`.
    /// A loopback or private API server address is refused unless the
    /// deployment allows private targets.
    pub fn create_cluster(&self, body: &UpsertClusterRequest) -> Result<Cluster> {
        self.send("POST", "/clusters", Query::none(), Some(body))
    }

    /// `PUT /clusters/{id}`
    /// Replaces a cluster's settings (admin) and reaches it again.
    pub fn update_cluster(&self, id: &str, body: &UpsertClusterRequest) -> Result<Cluster> {
        self.send(
            "PUT",
            &format!("/clusters/{id}", id = seg(id)),
            Query::none(),
            Some(body),
        )
    }

    /// `DELETE /clusters/{id}`
    /// Deletes a cluster (admin). 412 while an application deploys to it.
    pub fn delete_cluster(&self, id: &str) -> Result<()> {
        self.send(
            "DELETE",
            &format!("/clusters/{id}", id = seg(id)),
            Query::none(),
            None::<&()>,
        )
    }

    /// `GET /decisions`
    /// Decisions, optionally of one project; active ones unless `includeSuperseded`.
    pub fn list_decisions(&self, query: &ListDecisionsQuery) -> Result<Vec<Decision>> {
        self.send("GET", "/decisions", query.pairs(), None::<&()>)
    }

    /// `POST /decisions`
    /// Records a decision by hand.
    pub fn create_decision(&self, body: &CreateDecisionRequest) -> Result<Decision> {
        self.send("POST", "/decisions", Query::none(), Some(body))
    }

    /// `POST /decisions/{id}/supersede`
    /// Marks a decision as superseded, optionally by another one.
    pub fn supersede_decision(&self, id: &str, body: &SupersedeDecisionRequest) -> Result<Decision> {
        self.send(
            "POST",
            &format!("/decisions/{id}/supersede", id = seg(id)),
            Query::none(),
            Some(body),
        )
    }

    /// `GET /delivery/stats`
    /// Delivery counters, optionally of one project.
    pub fn delivery_stats(&self, query: &DeliveryStatsQuery) -> Result<DeliveryStats> {
        self.send("GET", "/delivery/stats", query.pairs(), None::<&()>)
    }

    /// `GET /deployment-runs/{id}`
    /// One deployment run.
    pub fn get_deployment_run(&self, id: &str) -> Result<DeploymentRun> {
        self.send(
            "GET",
            &format!("/deployment-runs/{id}", id = seg(id)),
            Query::none(),
            None::<&()>,
        )
    }

    /// `GET /diagrams/{id}`
    /// One diagram with its spec and Mermaid.
    pub fn get_diagram(&self, id: &str) -> Result<Diagram> {
        self.send(
            "GET",
            &format!("/diagrams/{id}", id = seg(id)),
            Query::none(),
            None::<&()>,
        )
    }

    /// `PATCH /diagrams/{id}`
    /// Edits the title, the spec (Mermaid is regenerated, `source` = `edited`) or
    /// the Mermaid source (`source` = `mermaid`, the spec is kept). Bumps the revision.
    pub fn update_diagram(&self, id: &str, body: &UpdateDiagramRequest) -> Result<Diagram> {
        self.send(
            "PATCH",
            &format!("/diagrams/{id}", id = seg(id)),
            Query::none(),
            Some(body),
        )
    }

    /// `DELETE /diagrams/{id}`
    /// Deletes a diagram.
    pub fn delete_diagram(&self, id: &str) -> Result<()> {
        self.send(
            "DELETE",
            &format!("/diagrams/{id}", id = seg(id)),
            Query::none(),
            None::<&()>,
        )
    }

    /// `GET /documents/{id}`
    /// One document with its markdown body.
    pub fn get_document(&self, id: &str) -> Result<Document> {
        self.send(
            "GET",
            &format!("/documents/{id}", id = seg(id)),
            Query::none(),
            None::<&()>,
        )
    }

    /// `PUT /environments/{id}`
    /// Replaces an environment's settings (admin). Environments declared in
    /// `.sdi.yml` answer 412: they are edited in the file.
    pub fn update_environment(&self, id: &str, body: &UpsertEnvironmentRequest) -> Result<Environment> {
        self.send(
            "PUT",
            &format!("/environments/{id}", id = seg(id)),
            Query::none(),
            Some(body),
        )
    }

    /// `DELETE /environments/{id}`
    /// Deletes an environment (admin) unless a deployment to it is still open.
    pub fn delete_environment(&self, id: &str) -> Result<()> {
        self.send(
            "DELETE",
            &format!("/environments/{id}", id = seg(id)),
            Query::none(),
            None::<&()>,
        )
    }

    /// `POST /environments/{id}/promote`
    /// Deploys a release to an environment (approver): creates a gated
    /// execution and starts it. Without `releaseId` the stage's candidate is
    /// promoted. Answers the run; `executionId` is where its steps, approvals
    /// and logs are.
    pub fn promote(&self, id: &str, body: &PromoteRequest) -> Result<DeploymentRun> {
        self.send(
            "POST",
            &format!("/environments/{id}/promote", id = seg(id)),
            Query::none(),
            Some(body),
        )
    }

    /// `POST /environments/{id}/rollback`
    /// Redeploys an earlier release of an environment (approver): the same
    /// plan under the `deploy.rollback` policy. Without `releaseId` it is the
    /// previous successful release.
    pub fn rollback(&self, id: &str, body: &RollbackRequest) -> Result<DeploymentRun> {
        self.send(
            "POST",
            &format!("/environments/{id}/rollback", id = seg(id)),
            Query::none(),
            Some(body),
        )
    }

    /// `GET /executions`
    /// Executions, newest first, optionally of one project. `before` pages
    /// backwards through time.
    pub fn list_executions(&self, query: &ListExecutionsQuery) -> Result<Vec<Execution>> {
        self.send("GET", "/executions", query.pairs(), None::<&()>)
    }

    /// `POST /executions`
    /// Creates an execution from a plan. It stays in `planning` until started.
    /// `adapter` picks the runtime (CONTRACT.md §5.4); `artifacts` are the files
    /// a `repo.open_pull_request` step commits.
    pub fn create_execution(&self, body: &CreateExecutionRequest) -> Result<Execution> {
        self.send("POST", "/executions", Query::none(), Some(body))
    }

    /// `GET /executions/{id}`
    /// One execution with its steps and, while paused, its failure.
    pub fn get_execution(&self, id: &str) -> Result<Execution> {
        self.send(
            "GET",
            &format!("/executions/{id}", id = seg(id)),
            Query::none(),
            None::<&()>,
        )
    }

    /// `POST /executions/{id}/cancel`
    /// Cancels an execution. Pending approvals expire.
    pub fn cancel_execution(&self, id: &str, body: &CancelExecutionRequest) -> Result<Execution> {
        self.send(
            "POST",
            &format!("/executions/{id}/cancel", id = seg(id)),
            Query::none(),
            Some(body),
        )
    }

    /// `GET /executions/{id}/events`
    /// Event log of an execution, in sequence order.
    pub fn list_events(&self, id: &str, query: &ListEventsQuery) -> Result<Vec<ExecutionEvent>> {
        self.send(
            "GET",
            &format!("/executions/{id}/events", id = seg(id)),
            query.pairs(),
            None::<&()>,
        )
    }

    /// `POST /executions/{id}/resolve`
    /// Answers a paused execution: picks a remediation or gives an instruction, then replans.
    pub fn resolve_failure(&self, id: &str, body: &ResolveFailureRequest) -> Result<Execution> {
        self.send(
            "POST",
            &format!("/executions/{id}/resolve", id = seg(id)),
            Query::none(),
            Some(body),
        )
    }

    /// `POST /executions/{id}/start`
    /// Runs the policy check and moves the plan to `waiting_for_approval` or `authorized`.
    pub fn start_execution(&self, id: &str, body: &StartExecutionRequest) -> Result<Execution> {
        self.send(
            "POST",
            &format!("/executions/{id}/start", id = seg(id)),
            Query::none(),
            Some(body),
        )
    }

    /// `POST /findings/{id}/decide`
    /// Accepts or dismisses a finding. Only accepted findings are published.
    pub fn decide_finding(&self, id: &str, body: &DecideFindingRequest) -> Result<Finding> {
        self.send(
            "POST",
            &format!("/findings/{id}/decide", id = seg(id)),
            Query::none(),
            Some(body),
        )
    }

    /// `POST /findings/{id}/draft-fix`
    /// Asks the workspace's model to write the replacement for the lines the
    /// finding points at (member). The answer is the finding with the draft as
    /// its `suggestion` and `suggestionSource` = `model`; its decision does not
    /// change, a person still accepts or dismisses it.
    pub fn draft_fix(&self, id: &str) -> Result<Finding> {
        self.send(
            "POST",
            &format!("/findings/{id}/draft-fix", id = seg(id)),
            Query::none(),
            None::<&()>,
        )
    }

    /// `GET /github/account`
    /// The account behind the configured GitHub token.
    pub fn get_account(&self) -> Result<GithubAccount> {
        self.send("GET", "/github/account", Query::none(), None::<&()>)
    }

    /// `GET /github/app/install-url`
    /// Where an organisation owner installs the SDI GitHub App.
    pub fn install_url(&self) -> Result<InstallUrl> {
        self.send("GET", "/github/app/install-url", Query::none(), None::<&()>)
    }

    /// `GET /github/repos`
    /// Repositories the token can see, optionally filtered by name.
    pub fn list_repos(&self, query: &ListReposQuery) -> Result<Vec<GithubRepo>> {
        self.send("GET", "/github/repos", query.pairs(), None::<&()>)
    }

    /// `GET /health`
    /// Gateway liveness. Answers without touching any service.
    pub fn health(&self) -> Result<Health> {
        self.send("GET", "/health", Query::none(), None::<&()>)
    }

    /// `GET /identities`
    /// Every identity with its current grants.
    pub fn list_identities(&self) -> Result<Vec<Identity>> {
        self.send("GET", "/identities", Query::none(), None::<&()>)
    }

    /// `POST /identities/{id}/grants`
    /// Issues a short-lived, scoped grant. Nothing is ever granted permanently.
    pub fn grant_permission(&self, id: &str, body: &GrantPermissionRequest) -> Result<Identity> {
        self.send(
            "POST",
            &format!("/identities/{id}/grants", id = seg(id)),
            Query::none(),
            Some(body),
        )
    }

    /// `GET /intelligence/stats`
    /// Counters of the intelligence store.
    pub fn intelligence_stats(&self) -> Result<IntelligenceStats> {
        self.send("GET", "/intelligence/stats", Query::none(), None::<&()>)
    }

    /// `GET /knowledge/search`
    /// Semantic search over everything indexed, best match first.
    pub fn search_knowledge(&self, query: &SearchKnowledgeQuery) -> Result<Vec<KnowledgeHit>> {
        self.send("GET", "/knowledge/search", query.pairs(), None::<&()>)
    }

    /// `GET /knowledge/stats`
    /// Counters of the knowledge store.
    pub fn knowledge_stats(&self) -> Result<KnowledgeStats> {
        self.send("GET", "/knowledge/stats", Query::none(), None::<&()>)
    }

    /// `GET /patterns`
    /// Catalog and learned patterns.
    pub fn list_patterns(&self, query: &ListPatternsQuery) -> Result<Vec<Pattern>> {
        self.send("GET", "/patterns", query.pairs(), None::<&()>)
    }

    /// `GET /patterns/{id}`
    /// One pattern with its plan template.
    pub fn get_pattern(&self, id: &str) -> Result<Pattern> {
        self.send(
            "GET",
            &format!("/patterns/{id}", id = seg(id)),
            Query::none(),
            None::<&()>,
        )
    }

    /// `GET /people`
    /// Names for the user ids rows carry as actors: who started a run, created
    /// a release, decided an approval, requested a review. Scoped to the current
    /// workspace (its members, its owner, and anyone in its own audit trail);
    /// an id it may not name is absent from the answer rather than an error, and
    /// values that are not user ids are ignored. One call names a whole page.
    pub fn resolve_people(&self, query: &ResolvePeopleQuery) -> Result<Vec<Person>> {
        self.send("GET", "/people", query.pairs(), None::<&()>)
    }

    /// `GET /policies`
    /// Every policy row (CONTRACT.md §5.2).
    pub fn list_policies(&self) -> Result<Vec<Policy>> {
        self.send("GET", "/policies", Query::none(), None::<&()>)
    }

    /// `PATCH /policies/{actionType}`
    /// Changes the decision of an editable policy.
    pub fn update_policy(&self, action_type: &str, body: &UpdatePolicyRequest) -> Result<Policy> {
        self.send(
            "PATCH",
            &format!("/policies/{action_type}", action_type = seg(action_type)),
            Query::none(),
            Some(body),
        )
    }

    /// `GET /projects`
    /// Every connected project.
    pub fn list_projects(&self) -> Result<Vec<Project>> {
        self.send("GET", "/projects", Query::none(), None::<&()>)
    }

    /// `POST /projects`
    /// Connects a repository and queues its first scan.
    pub fn connect_project(&self, body: &ConnectProjectRequest) -> Result<Project> {
        self.send("POST", "/projects", Query::none(), Some(body))
    }

    /// `GET /projects/{id}`
    /// One project.
    pub fn get_project(&self, id: &str) -> Result<Project> {
        self.send(
            "GET",
            &format!("/projects/{id}", id = seg(id)),
            Query::none(),
            None::<&()>,
        )
    }

    /// `DELETE /projects/{id}`
    /// Disconnects a project and deletes everything known about it.
    pub fn delete_project(&self, id: &str) -> Result<()> {
        self.send(
            "DELETE",
            &format!("/projects/{id}", id = seg(id)),
            Query::none(),
            None::<&()>,
        )
    }

    /// `GET /projects/{id}/config`
    /// What the repository declares in `.sdi.yml` (CONTRACT.md §12). A project
    /// without the file answers `present: false`.
    pub fn get_config(&self, id: &str) -> Result<ProjectConfig> {
        self.send(
            "GET",
            &format!("/projects/{id}/config", id = seg(id)),
            Query::none(),
            None::<&()>,
        )
    }

    /// `GET /projects/{id}/delivery/artifacts`
    /// The files that wire the project's CI to its registry and its
    /// environments' deployers (build and deploy workflows, Flux or Argo CD
    /// manifests, `Jenkinsfile`, `azure-pipelines.yml`), generated from facts
    /// for the deployer kinds the project uses. Answers 501 while the
    /// intelligence service does not generate them.
    pub fn delivery_artifacts(&self, id: &str) -> Result<DeliveryArtifacts> {
        self.send(
            "GET",
            &format!("/projects/{id}/delivery/artifacts", id = seg(id)),
            Query::none(),
            None::<&()>,
        )
    }

    /// `GET /projects/{id}/dependencies`
    /// Declared dependencies with ecosystem counts and Dependabot status.
    pub fn list_dependencies(&self, id: &str) -> Result<DependenciesResponse> {
        self.send(
            "GET",
            &format!("/projects/{id}/dependencies", id = seg(id)),
            Query::none(),
            None::<&()>,
        )
    }

    /// `GET /projects/{id}/deployment-runs`
    /// A project's promotions and rollbacks, newest first, optionally of one
    /// environment. `before` pages backwards.
    pub fn list_deployment_runs(&self, id: &str, query: &ListDeploymentRunsQuery) -> Result<Vec<DeploymentRun>> {
        self.send(
            "GET",
            &format!("/projects/{id}/deployment-runs", id = seg(id)),
            query.pairs(),
            None::<&()>,
        )
    }

    /// `GET /projects/{id}/deployments`
    /// Deployments observed at the provider, with aggregate stats.
    pub fn list_deployments(&self, id: &str, query: &ListDeploymentsQuery) -> Result<DeploymentsResponse> {
        self.send(
            "GET",
            &format!("/projects/{id}/deployments", id = seg(id)),
            query.pairs(),
            None::<&()>,
        )
    }

    /// `GET /projects/{id}/diagrams`
    /// Diagrams of a project, newest first, without their spec and Mermaid.
    pub fn list_diagrams(&self, id: &str, query: &ListDiagramsQuery) -> Result<Vec<Diagram>> {
        self.send(
            "GET",
            &format!("/projects/{id}/diagrams", id = seg(id)),
            query.pairs(),
            None::<&()>,
        )
    }

    /// `POST /projects/{id}/diagrams`
    /// Builds a diagram from the knowledge graph, repository tree and key files.
    /// For `custom`, the prompt is free text or Mermaid source to import.
    pub fn generate_diagram(&self, id: &str, body: &GenerateDiagramRequest) -> Result<Diagram> {
        self.send(
            "POST",
            &format!("/projects/{id}/diagrams", id = seg(id)),
            Query::none(),
            Some(body),
        )
    }

    /// `GET /projects/{id}/documents`
    /// Documents of a project, newest first, without their markdown bodies.
    pub fn list_documents(&self, id: &str, query: &ListDocumentsQuery) -> Result<Vec<Document>> {
        self.send(
            "GET",
            &format!("/projects/{id}/documents", id = seg(id)),
            query.pairs(),
            None::<&()>,
        )
    }

    /// `POST /projects/{id}/documents`
    /// Generates a document from the knowledge model.
    pub fn generate_document(&self, id: &str, body: &GenerateDocumentRequest) -> Result<Document> {
        self.send(
            "POST",
            &format!("/projects/{id}/documents", id = seg(id)),
            Query::none(),
            Some(body),
        )
    }

    /// `GET /projects/{id}/environments`
    /// A project's environments in promotion order.
    pub fn list_environments(&self, id: &str) -> Result<Vec<Environment>> {
        self.send(
            "GET",
            &format!("/projects/{id}/environments", id = seg(id)),
            Query::none(),
            None::<&()>,
        )
    }

    /// `POST /projects/{id}/environments`
    /// Adds an environment to a project (admin). A refused setting is named
    /// in the message (`config.path is required for gitops_flux environments`).
    pub fn create_environment(&self, id: &str, body: &UpsertEnvironmentRequest) -> Result<Environment> {
        self.send(
            "POST",
            &format!("/projects/{id}/environments", id = seg(id)),
            Query::none(),
            Some(body),
        )
    }

    /// `GET /projects/{id}/facts`
    /// Facts of a project, optionally filtered by kind and category.
    pub fn list_facts(&self, id: &str, query: &ListFactsQuery) -> Result<Vec<Fact>> {
        self.send(
            "GET",
            &format!("/projects/{id}/facts", id = seg(id)),
            query.pairs(),
            None::<&()>,
        )
    }

    /// `GET /projects/{id}/file`
    /// One file's text at the scanned commit, with the facts detected from it.
    pub fn get_repo_file(&self, id: &str, query: &GetRepoFileQuery) -> Result<RepoFile> {
        self.send(
            "GET",
            &format!("/projects/{id}/file", id = seg(id)),
            query.pairs(),
            None::<&()>,
        )
    }

    /// `GET /projects/{id}/graph`
    /// Knowledge graph of a project.
    pub fn get_graph(&self, id: &str, query: &GetGraphQuery) -> Result<Graph> {
        self.send(
            "GET",
            &format!("/projects/{id}/graph", id = seg(id)),
            query.pairs(),
            None::<&()>,
        )
    }

    /// `POST /projects/{id}/impact`
    /// What a change to one node or path would touch.
    pub fn analyze_impact(&self, id: &str, body: &AnalyzeImpactRequest) -> Result<ImpactAnalysis> {
        self.send(
            "POST",
            &format!("/projects/{id}/impact", id = seg(id)),
            Query::none(),
            Some(body),
        )
    }

    /// `GET /projects/{id}/maturity`
    /// Delivery maturity: eight axes 0–100 with findings and the patterns that
    /// would raise each (CONTRACT.md §13).
    pub fn get_maturity(&self, id: &str) -> Result<MaturityScore> {
        self.send(
            "GET",
            &format!("/projects/{id}/maturity", id = seg(id)),
            Query::none(),
            None::<&()>,
        )
    }

    /// `PATCH /projects/{id}/mode`
    /// Switches a project between observe and execute mode.
    pub fn set_project_mode(&self, id: &str, body: &SetProjectModeRequest) -> Result<Project> {
        self.send(
            "PATCH",
            &format!("/projects/{id}/mode", id = seg(id)),
            Query::none(),
            Some(body),
        )
    }

    /// `GET /projects/{id}/pipeline`
    /// The pipeline of a project: its stages in order with the current
    /// release, the last run, live health and the promotable candidate, plus
    /// the 30-day success rate, deployment count and median lead time.
    pub fn get_pipeline(&self, id: &str) -> Result<DeliveryPipeline> {
        self.send(
            "GET",
            &format!("/projects/{id}/pipeline", id = seg(id)),
            Query::none(),
            None::<&()>,
        )
    }

    /// `GET /projects/{id}/pipeline-runs`
    /// Pipeline runs observed at the provider, with aggregate stats.
    pub fn list_pipeline_runs(&self, id: &str, query: &ListPipelineRunsQuery) -> Result<PipelineRunsResponse> {
        self.send(
            "GET",
            &format!("/projects/{id}/pipeline-runs", id = seg(id)),
            query.pairs(),
            None::<&()>,
        )
    }

    /// `GET /projects/{id}/pipelines`
    /// Pipeline definitions found in the repository.
    pub fn list_pipelines(&self, id: &str) -> Result<Vec<Pipeline>> {
        self.send(
            "GET",
            &format!("/projects/{id}/pipelines", id = seg(id)),
            Query::none(),
            None::<&()>,
        )
    }

    /// `GET /projects/{id}/pull-requests`
    /// Pull requests of a project from the knowledge cache (synced from GitHub
    /// on `refresh` or when empty), each with the id of its latest SDI review.
    pub fn list_pull_requests(&self, id: &str, query: &ListPullRequestsQuery) -> Result<PullRequestsResponse> {
        self.send(
            "GET",
            &format!("/projects/{id}/pull-requests", id = seg(id)),
            query.pairs(),
            None::<&()>,
        )
    }

    /// `GET /projects/{id}/pull-requests/{number}`
    /// One pull request with its changed files, bounded diff (≤ 300 KB, ≤ 200
    /// files), touched facts and impacted graph nodes.
    pub fn get_pull_request(&self, id: &str, number: i64) -> Result<PullRequest> {
        self.send(
            "GET",
            &format!(
                "/projects/{id}/pull-requests/{number}",
                id = seg(id),
                number = seg(number)
            ),
            Query::none(),
            None::<&()>,
        )
    }

    /// `POST /projects/{id}/pull-requests/{number}/merge`
    /// Asks for the pull request to be merged (approver): creates an execution
    /// that verifies the head again, merges exactly that commit and, when
    /// asked, deletes the branch. The merge step waits for approval unless the
    /// workspace set the `repo.merge_pull_request` policy to `auto`.
    pub fn merge_pull_request(&self, id: &str, number: i64, body: &MergePullRequestRequest) -> Result<MergeResult> {
        self.send(
            "POST",
            &format!(
                "/projects/{id}/pull-requests/{number}/merge",
                id = seg(id),
                number = seg(number)
            ),
            Query::none(),
            Some(body),
        )
    }

    /// `GET /projects/{id}/pull-requests/{number}/merge-readiness`
    /// Whether the pull request can be merged now and what stands in the way:
    /// GitHub read at this moment (state, conflicts, checks, reviews, branch
    /// protection) plus SDI's own gate (its review of the head commit).
    pub fn merge_readiness(&self, id: &str, number: i64) -> Result<MergeReadiness> {
        self.send(
            "GET",
            &format!(
                "/projects/{id}/pull-requests/{number}/merge-readiness",
                id = seg(id),
                number = seg(number)
            ),
            Query::none(),
            None::<&()>,
        )
    }

    /// `POST /projects/{id}/pull-requests/{number}/reviews`
    /// Starts a review of the pull request at its current head commit and
    /// returns at once; progress arrives as `review` events. Starting a review
    /// that already exists for the head returns it (a failed one is retried).
    pub fn start_review(&self, id: &str, number: i64) -> Result<Review> {
        self.send(
            "POST",
            &format!(
                "/projects/{id}/pull-requests/{number}/reviews",
                id = seg(id),
                number = seg(number)
            ),
            Query::none(),
            None::<&()>,
        )
    }

    /// `GET /projects/{id}/questions`
    /// Open questions of a project (and answered ones unless `onlyOpen`).
    pub fn list_questions(&self, id: &str, query: &ListQuestionsQuery) -> Result<Vec<Question>> {
        self.send(
            "GET",
            &format!("/projects/{id}/questions", id = seg(id)),
            query.pairs(),
            None::<&()>,
        )
    }

    /// `GET /projects/{id}/releases`
    /// A project's releases, newest first. `before` pages backwards.
    pub fn list_releases(&self, id: &str, query: &ListReleasesQuery) -> Result<Vec<Release>> {
        self.send(
            "GET",
            &format!("/projects/{id}/releases", id = seg(id)),
            query.pairs(),
            None::<&()>,
        )
    }

    /// `POST /projects/{id}/releases`
    /// Cuts a release by hand (member): by default the default branch head,
    /// tagged with its short SHA. Creating the same tag twice returns the
    /// release that exists.
    pub fn create_release(&self, id: &str, body: &CreateReleaseRequest) -> Result<Release> {
        self.send(
            "POST",
            &format!("/projects/{id}/releases", id = seg(id)),
            Query::none(),
            Some(body),
        )
    }

    /// `GET /projects/{id}/scans`
    /// Scans of a project, newest first.
    pub fn list_scans(&self, id: &str, query: &ListScansQuery) -> Result<Vec<Scan>> {
        self.send(
            "GET",
            &format!("/projects/{id}/scans", id = seg(id)),
            query.pairs(),
            None::<&()>,
        )
    }

    /// `POST /projects/{id}/scans`
    /// Queues a new scan of the project's default branch.
    pub fn start_scan(&self, id: &str) -> Result<Scan> {
        self.send(
            "POST",
            &format!("/projects/{id}/scans", id = seg(id)),
            Query::none(),
            None::<&()>,
        )
    }

    /// `GET /projects/{id}/security`
    /// The project's vulnerable dependencies: Dependabot's open alerts when
    /// GitHub serves them, else the manifest versions looked up at OSV
    /// (`source` says which, `sourceNote` why), with the state of Dependabot on
    /// the repository. Cached 5 minutes; `refresh=true` asks again.
    pub fn security_overview(&self, id: &str, query: &SecurityOverviewQuery) -> Result<SecurityOverview> {
        self.send(
            "GET",
            &format!("/projects/{id}/security", id = seg(id)),
            query.pairs(),
            None::<&()>,
        )
    }

    /// `POST /projects/{id}/security/dependabot`
    /// Turns Dependabot on for the repository (admin): alerts, security
    /// updates and/or a pull request that adds `.github/dependabot.yml`,
    /// through an execution. Changing repository settings needs a timed
    /// `repository:admin` grant, so its first run pauses for access.
    pub fn configure_dependabot(
        &self,
        id: &str,
        body: &ConfigureDependabotRequest,
    ) -> Result<ConfigureDependabotResult> {
        self.send(
            "POST",
            &format!("/projects/{id}/security/dependabot", id = seg(id)),
            Query::none(),
            Some(body),
        )
    }

    /// `GET /projects/{id}/similar`
    /// Projects that look like this one, most similar first.
    pub fn list_similar_projects(&self, id: &str, query: &ListSimilarProjectsQuery) -> Result<Vec<SimilarProject>> {
        self.send(
            "GET",
            &format!("/projects/{id}/similar", id = seg(id)),
            query.pairs(),
            None::<&()>,
        )
    }

    /// `GET /projects/{id}/tree`
    /// Every file and directory of the repository at the scanned commit.
    pub fn get_repo_tree(&self, id: &str) -> Result<RepoTree> {
        self.send(
            "GET",
            &format!("/projects/{id}/tree", id = seg(id)),
            Query::none(),
            None::<&()>,
        )
    }

    /// `GET /projects/{id}/understanding`
    /// TL;DR and deep-dive understanding of a project.
    pub fn get_understanding(&self, id: &str) -> Result<Understanding> {
        self.send(
            "GET",
            &format!("/projects/{id}/understanding", id = seg(id)),
            Query::none(),
            None::<&()>,
        )
    }

    /// `GET /proposals`
    /// Proposals, optionally of one project.
    pub fn list_proposals(&self, query: &ListProposalsQuery) -> Result<Vec<Proposal>> {
        self.send("GET", "/proposals", query.pairs(), None::<&()>)
    }

    /// `POST /proposals`
    /// Generates a ranked, evidence-backed proposal for a project. A
    /// `budgetMonthlyUsd` becomes a constraint the options are marked against.
    pub fn generate_proposal(&self, body: &GenerateProposalRequest) -> Result<Proposal> {
        self.send("POST", "/proposals", Query::none(), Some(body))
    }

    /// `GET /proposals/{id}`
    /// One proposal with its options. Artifacts are summarised as
    /// `artifactCount`; fetch them per option.
    pub fn get_proposal(&self, id: &str) -> Result<Proposal> {
        self.send(
            "GET",
            &format!("/proposals/{id}", id = seg(id)),
            Query::none(),
            None::<&()>,
        )
    }

    /// `POST /proposals/{id}/accept`
    /// Accepts an option (the recommended one by default), optionally creating
    /// an execution on the chosen adapter.
    pub fn accept_proposal(&self, id: &str, body: &AcceptProposalRequest) -> Result<Proposal> {
        self.send(
            "POST",
            &format!("/proposals/{id}/accept", id = seg(id)),
            Query::none(),
            Some(body),
        )
    }

    /// `GET /proposals/{id}/messages`
    /// Negotiation thread of a proposal, oldest first.
    pub fn list_messages(&self, id: &str) -> Result<Vec<Message>> {
        self.send(
            "GET",
            &format!("/proposals/{id}/messages", id = seg(id)),
            Query::none(),
            None::<&()>,
        )
    }

    /// `POST /proposals/{id}/messages`
    /// One negotiation turn. May re-rank the options and change the recommendation.
    pub fn negotiate(&self, id: &str, body: &NegotiateRequest) -> Result<NegotiateResponse> {
        self.send(
            "POST",
            &format!("/proposals/{id}/messages", id = seg(id)),
            Query::none(),
            Some(body),
        )
    }

    /// `GET /proposals/{id}/options/{optionId}/artifacts`
    /// The generated files of one option, complete and ready to commit. Kept
    /// off the proposal body because they can be large.
    pub fn list_option_artifacts(&self, id: &str, option_id: &str) -> Result<Vec<Artifact>> {
        self.send(
            "GET",
            &format!(
                "/proposals/{id}/options/{option_id}/artifacts",
                id = seg(id),
                option_id = seg(option_id)
            ),
            Query::none(),
            None::<&()>,
        )
    }

    /// `POST /proposals/{id}/pull-request`
    /// Accepts an option and opens a pull request with its generated files:
    /// an execution on the `github` adapter (`repo.checkout` →
    /// `repo.open_pull_request`). The returned proposal carries the
    /// `executionId`; the execution's `outputs.pull_request_url` appears once
    /// the step succeeds.
    pub fn open_pull_request(&self, id: &str, body: &OpenPullRequestRequest) -> Result<Proposal> {
        self.send(
            "POST",
            &format!("/proposals/{id}/pull-request", id = seg(id)),
            Query::none(),
            Some(body),
        )
    }

    /// `POST /proposals/{id}/reject`
    /// Rejects a proposal with a reason.
    pub fn reject_proposal(&self, id: &str, body: &RejectProposalRequest) -> Result<Proposal> {
        self.send(
            "POST",
            &format!("/proposals/{id}/reject", id = seg(id)),
            Query::none(),
            Some(body),
        )
    }

    /// `POST /questions/{id}/answer`
    /// Answers a question. Asked once, remembered afterwards.
    pub fn answer_question(&self, id: &str, body: &AnswerQuestionRequest) -> Result<Question> {
        self.send(
            "POST",
            &format!("/questions/{id}/answer", id = seg(id)),
            Query::none(),
            Some(body),
        )
    }

    /// `GET /registries`
    /// The workspace's image registries, the default first. A workspace that
    /// never configured one has `ghcr.io/<its GitHub login>`.
    pub fn list_registries(&self) -> Result<Vec<Registry>> {
        self.send("GET", "/registries", Query::none(), None::<&()>)
    }

    /// `POST /registries`
    /// Adds a registry (admin). Credentials are named workspace secrets.
    pub fn create_registry(&self, body: &UpsertRegistryRequest) -> Result<Registry> {
        self.send("POST", "/registries", Query::none(), Some(body))
    }

    /// `PUT /registries/{id}`
    /// Replaces a registry's settings (admin).
    pub fn update_registry(&self, id: &str, body: &UpsertRegistryRequest) -> Result<Registry> {
        self.send(
            "PUT",
            &format!("/registries/{id}", id = seg(id)),
            Query::none(),
            Some(body),
        )
    }

    /// `DELETE /registries/{id}`
    /// Deletes a registry (admin). The default and registries in use stay.
    pub fn delete_registry(&self, id: &str) -> Result<()> {
        self.send(
            "DELETE",
            &format!("/registries/{id}", id = seg(id)),
            Query::none(),
            None::<&()>,
        )
    }

    /// `GET /releases/{id}`
    /// One release with its notes.
    pub fn get_release(&self, id: &str) -> Result<Release> {
        self.send(
            "GET",
            &format!("/releases/{id}", id = seg(id)),
            Query::none(),
            None::<&()>,
        )
    }

    /// `GET /reviews`
    /// Reviews, newest first, without their summary and findings.
    pub fn list_reviews(&self, query: &ListReviewsQuery) -> Result<Vec<Review>> {
        self.send("GET", "/reviews", query.pairs(), None::<&()>)
    }

    /// `GET /reviews/{id}`
    /// One review with its rail, summary and findings.
    pub fn get_review(&self, id: &str) -> Result<Review> {
        self.send(
            "GET",
            &format!("/reviews/{id}", id = seg(id)),
            Query::none(),
            None::<&()>,
        )
    }

    /// `POST /reviews/{id}/apply-fixes`
    /// Commits the suggestion of every accepted finding that no fix execution
    /// carries yet to the pull request branch (approver, like every request that
    /// writes to the repository): one commit on top of
    /// the reviewed head, through an execution that waits for approval. The
    /// answer is the review, whose `fixExecutionId` is that execution.
    pub fn apply_fixes(&self, id: &str) -> Result<Review> {
        self.send(
            "POST",
            &format!("/reviews/{id}/apply-fixes", id = seg(id)),
            Query::none(),
            None::<&()>,
        )
    }

    /// `POST /reviews/{id}/publish`
    /// Posts the review to GitHub: the summary as the body and one comment per
    /// accepted finding (suggestions become GitHub suggestions). Never automatic.
    pub fn publish_review(&self, id: &str, body: &PublishReviewRequest) -> Result<Review> {
        self.send(
            "POST",
            &format!("/reviews/{id}/publish", id = seg(id)),
            Query::none(),
            Some(body),
        )
    }

    /// `GET /scans/{id}`
    /// One scan with its stages.
    pub fn get_scan(&self, id: &str) -> Result<Scan> {
        self.send("GET", &format!("/scans/{id}", id = seg(id)), Query::none(), None::<&()>)
    }

    /// `GET /settings`
    /// Scanner limits and ranking defaults, composed from both services.
    pub fn get_settings(&self) -> Result<Settings> {
        self.send("GET", "/settings", Query::none(), None::<&()>)
    }

    /// `PATCH /settings`
    /// Changes either part (or both). Omitted fields keep their current value.
    /// A part that is not in the body is read back unchanged.
    pub fn update_settings(&self, body: &UpdateSettingsRequest) -> Result<Settings> {
        self.send("PATCH", "/settings", Query::none(), Some(body))
    }

    /// `POST /settings/reasoner/test`
    /// Makes one tiny call to the workspace's model and says what came back,
    /// or names the setting that keeps the model from being called: the data
    /// control, the reasoner choice, a missing key, a missing model name, the
    /// daily cap, or what the provider answered (its status, never its body).
    /// A misconfiguration is an answer here, not an error. Admin; the call
    /// counts against the daily token cap.
    pub fn test_reasoner(&self) -> Result<ReasonerTest> {
        self.send("POST", "/settings/reasoner/test", Query::none(), None::<&()>)
    }

    /// `GET /system/status`
    /// gRPC health of every backing service (identity included), checked concurrently.
    pub fn system_status(&self) -> Result<SystemStatus> {
        self.send("GET", "/system/status", Query::none(), None::<&()>)
    }

    /// `GET /workspaces`
    /// Every workspace the signed-in user can open, personal first.
    pub fn list_workspaces(&self) -> Result<Vec<Workspace>> {
        self.send("GET", "/workspaces", Query::none(), None::<&()>)
    }

    /// `GET /workspaces/{id}`
    /// One workspace the user can open (403 otherwise).
    pub fn get_workspace(&self, id: &str) -> Result<Workspace> {
        self.send(
            "GET",
            &format!("/workspaces/{id}", id = seg(id)),
            Query::none(),
            None::<&()>,
        )
    }

    /// `DELETE /workspaces/{id}`
    /// Deletes everything the platform stores for the workspace (owner):
    /// every knowledge, intelligence, execution and gitops row, the workspace's
    /// secrets, then the GitHub App installation record. The deletion itself
    /// is audited.
    pub fn delete_workspace(&self, id: &str) -> Result<WorkspaceDeleted> {
        self.send(
            "DELETE",
            &format!("/workspaces/{id}", id = seg(id)),
            Query::none(),
            None::<&()>,
        )
    }

    /// `GET /workspaces/{id}/audit`
    /// Audit entries, newest first (admin). Page with `before`.
    pub fn list_audit(&self, id: &str, query: &ListAuditQuery) -> Result<Vec<AuditEntry>> {
        self.send(
            "GET",
            &format!("/workspaces/{id}/audit", id = seg(id)),
            query.pairs(),
            None::<&()>,
        )
    }

    /// `GET /workspaces/{id}/data-controls`
    /// What the workspace lets SDI store (CONTRACT.md §19).
    pub fn get_data_controls(&self, id: &str) -> Result<DataControls> {
        self.send(
            "GET",
            &format!("/workspaces/{id}/data-controls", id = seg(id)),
            Query::none(),
            None::<&()>,
        )
    }

    /// `PATCH /workspaces/{id}/data-controls`
    /// Changes the data controls (admin). Omitted fields keep their value.
    pub fn update_data_controls(&self, id: &str, body: &UpdateDataControlsRequest) -> Result<DataControls> {
        self.send(
            "PATCH",
            &format!("/workspaces/{id}/data-controls", id = seg(id)),
            Query::none(),
            Some(body),
        )
    }

    /// `PUT /workspaces/{id}/data-controls/reasoner-key`
    /// Stores the workspace's own model API key, encrypted at rest (admin).
    /// An empty key removes it. The key is never returned.
    pub fn set_reasoner_key(&self, id: &str, body: &SetReasonerKeyRequest) -> Result<DataControls> {
        self.send(
            "PUT",
            &format!("/workspaces/{id}/data-controls/reasoner-key", id = seg(id)),
            Query::none(),
            Some(body),
        )
    }

    /// `POST /workspaces/{id}/data/export`
    /// Everything stored for the workspace as one JSON document (admin),
    /// streamed: workspace, members, data controls, every knowledge,
    /// intelligence and execution row by entity, and the audit trail.
    pub fn export_data(&self, id: &str) -> Result<DataExport> {
        self.send(
            "POST",
            &format!("/workspaces/{id}/data/export", id = seg(id)),
            Query::none(),
            None::<&()>,
        )
    }

    /// `POST /workspaces/{id}/data/purge-code-cache`
    /// Drops every cached file content and tree of the workspace (admin).
    pub fn purge_code_cache(&self, id: &str) -> Result<PurgeResult> {
        self.send(
            "POST",
            &format!("/workspaces/{id}/data/purge-code-cache", id = seg(id)),
            Query::none(),
            None::<&()>,
        )
    }

    /// `GET /workspaces/{id}/members`
    /// Members synced from GitHub with their derived and effective roles.
    pub fn list_members(&self, id: &str) -> Result<MembersResponse> {
        self.send(
            "GET",
            &format!("/workspaces/{id}/members", id = seg(id)),
            Query::none(),
            None::<&()>,
        )
    }

    /// `POST /workspaces/{id}/members/sync`
    /// Re-reads organisation members and teams from GitHub (admin).
    pub fn sync_members(&self, id: &str) -> Result<MembersResponse> {
        self.send(
            "POST",
            &format!("/workspaces/{id}/members/sync", id = seg(id)),
            Query::none(),
            None::<&()>,
        )
    }

    /// `PATCH /workspaces/{id}/members/{userId}`
    /// Narrows a member's role below what GitHub grants (admin). Null clears the override.
    pub fn update_member_role(&self, id: &str, user_id: &str, body: &UpdateMemberRoleRequest) -> Result<Member> {
        self.send(
            "PATCH",
            &format!(
                "/workspaces/{id}/members/{user_id}",
                id = seg(id),
                user_id = seg(user_id)
            ),
            Query::none(),
            Some(body),
        )
    }

    /// `GET /workspaces/{id}/secrets`
    /// The workspace's secrets (admin): names, a 4-character hint and a
    /// description. Values are write-only; no route returns one.
    pub fn list_secrets(&self, id: &str) -> Result<Vec<SecretInfo>> {
        self.send(
            "GET",
            &format!("/workspaces/{id}/secrets", id = seg(id)),
            Query::none(),
            None::<&()>,
        )
    }

    /// `PUT /workspaces/{id}/secrets/{name}`
    /// Stores or replaces a workspace secret (admin). Deployers and registries
    /// reference it by `name` (upper snake case, e.g. `JENKINS_TOKEN`); the
    /// value is encrypted at rest and never returned.
    pub fn set_secret(&self, id: &str, name: &str, body: &SetSecretRequest) -> Result<SecretInfo> {
        self.send(
            "PUT",
            &format!("/workspaces/{id}/secrets/{name}", id = seg(id), name = seg(name)),
            Query::none(),
            Some(body),
        )
    }

    /// `DELETE /workspaces/{id}/secrets/{name}`
    /// Deletes a workspace secret (admin). Deployers that name it fail with a
    /// message saying so until it is stored again.
    pub fn delete_secret(&self, id: &str, name: &str) -> Result<()> {
        self.send(
            "DELETE",
            &format!("/workspaces/{id}/secrets/{name}", id = seg(id), name = seg(name)),
            Query::none(),
            None::<&()>,
        )
    }
}
