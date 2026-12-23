// Written by sdi-client-codegen from contracts/openapi.json. Do not edit: run scripts/api-contract.sh.
use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Body of `POST /proposals/{id}/accept`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AcceptProposalRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub adapter: Option<Adapter>,
    /// Hand the plan to the execution service straight away.
    #[serde(rename = "createExecution", skip_serializing_if = "Option::is_none")]
    pub create_execution: Option<bool>,
    /// Option to accept. Empty accepts the recommended option.
    #[serde(rename = "optionId", skip_serializing_if = "Option::is_none")]
    pub option_id: Option<String>,
}

string_enum! {
    /// Runtime that runs a whole execution (CONTRACT.md §5.4). The proto carries
    /// it as a free string; the API narrows it to the adapters that exist so a
    /// typo is a 400 here instead of an `INVALID_ARGUMENT` three hops later.
    pub enum Adapter {
        Simulated = "simulated",
        Docker = "docker",
        Github = "github",
    }
}

/// Body of `POST /projects/{id}/impact`. One of `nodeId` or `path` is required.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AnalyzeImpactRequest {
    /// Maximum hops to walk. 0 uses the service default.
    #[serde(rename = "maxDepth", skip_serializing_if = "Option::is_none")]
    pub max_depth: Option<i64>,
    /// Graph node to start from.
    #[serde(rename = "nodeId", skip_serializing_if = "Option::is_none")]
    pub node_id: Option<String>,
    /// Repository path to start from.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

/// Body of `POST /questions/{id}/answer`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AnswerQuestionRequest {
    /// One of the options, or free text when allowed.
    pub answer: String,
}

/// A path in a repository deployed to a namespace of a cluster.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Application {
    /// Cluster it deploys to.
    #[serde(rename = "clusterId")]
    pub cluster_id: String,
    /// That cluster's name.
    #[serde(rename = "clusterName")]
    pub cluster_name: String,
    /// Why the last comparison could not complete, as sentences (render failed, cluster unreachable, …); empty when it did. Lists carry the first only.
    pub conditions: Vec<String>,
    /// When it was created.
    #[serde(rename = "createdAt")]
    pub created_at: DateTime<Utc>,
    /// Why it has that health; null when nothing was said.
    #[serde(rename = "healthMessage", skip_serializing_if = "Option::is_none")]
    pub health_message: Option<String>,
    /// The worst health of its resources.
    #[serde(rename = "healthStatus")]
    pub health_status: HealthStatus,
    /// Application id.
    pub id: String,
    /// Name, unique within the project.
    pub name: String,
    /// Destination namespace; null uses the cluster's default namespace.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub namespace: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub operation: Option<ApplicationOperation>,
    /// Of those, the ones that are not synced.
    #[serde(rename = "outOfSyncCount")]
    pub out_of_sync_count: i64,
    /// Project it belongs to (its executions run there).
    #[serde(rename = "projectId")]
    pub project_id: String,
    /// When it was last compared with the cluster; null before the first comparison.
    #[serde(rename = "reconciledAt", skip_serializing_if = "Option::is_none")]
    pub reconciled_at: Option<DateTime<Utc>>,
    /// Resources it manages.
    #[serde(rename = "resourceCount")]
    pub resource_count: i64,
    /// What it manages, live or desired. Only `GET /applications/{id}` and the refresh answer carry them; lists leave this empty.
    pub resources: Vec<ResourceStatus>,
    /// The commit the last comparison rendered; null before the first.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
    /// Where the desired state comes from.
    pub source: ApplicationSource,
    /// When it syncs without an execution.
    #[serde(rename = "syncPolicy")]
    pub sync_policy: SyncPolicy,
    /// `synced`, `out_of_sync` or `unknown`.
    #[serde(rename = "syncStatus")]
    pub sync_status: SyncStatus,
    /// The commit the last successful sync applied; null before the first.
    #[serde(rename = "syncedRevision", skip_serializing_if = "Option::is_none")]
    pub synced_revision: Option<String>,
    /// When it last changed.
    #[serde(rename = "updatedAt")]
    pub updated_at: DateTime<Utc>,
}

/// Per-resource differences between desired and live.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ApplicationDiff {
    /// Every managed resource, matching or not.
    pub resources: Vec<ResourceDiff>,
    /// The commit the desired state was rendered from; null when the service did not say.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
}

/// The operation in flight, or the last one that ran.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ApplicationOperation {
    /// The execution that runs it; null for an automated sync.
    #[serde(rename = "executionId", skip_serializing_if = "Option::is_none")]
    pub execution_id: Option<String>,
    /// When it ended; null while it runs.
    #[serde(rename = "finishedAt", skip_serializing_if = "Option::is_none")]
    pub finished_at: Option<DateTime<Utc>>,
    /// The user id that asked, `system` for an automated sync.
    #[serde(rename = "initiatedBy")]
    pub initiated_by: String,
    /// `sync` or `rollback`.
    pub kind: OperationKind,
    /// What happened, as a sentence; null when there is nothing to say.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// Where it is, or how it ended.
    pub phase: OperationPhase,
    /// The commit it applies; null before it was resolved.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
    /// When it started.
    #[serde(rename = "startedAt")]
    pub started_at: DateTime<Utc>,
}

/// Where the desired state comes from (Argo CD's `spec.source`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ApplicationSource {
    /// Helm: `--set` parameters, applied after the values files.
    #[serde(rename = "helmParameters")]
    pub helm_parameters: BTreeMap<String, String>,
    /// Helm: release name; null uses the application name.
    #[serde(rename = "helmReleaseName", skip_serializing_if = "Option::is_none")]
    pub helm_release_name: Option<String>,
    /// Helm: values files relative to `path`, applied in order.
    #[serde(rename = "helmValueFiles")]
    pub helm_value_files: Vec<String>,
    /// Kustomize: image overrides (`name=newName:tag`, `name:tag` or `name@sha256:…`).
    #[serde(rename = "kustomizeImages")]
    pub kustomize_images: Vec<String>,
    /// Directory inside the repository; null is its root.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Directory sources: include subdirectories.
    pub recurse: bool,
    /// `owner/name` on the workspace's GitHub; null is the project's repository.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repo: Option<String>,
    /// Branch, tag or commit SHA; null is the repository's default branch.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r#type: Option<SourceType>,
}

/// The source in an application's create or update body; every field may
/// be left out.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ApplicationSourceInput {
    /// Helm: `--set` parameters, applied after the values files.
    #[serde(rename = "helmParameters", skip_serializing_if = "Option::is_none")]
    pub helm_parameters: Option<BTreeMap<String, String>>,
    /// Helm: release name; null uses the application name.
    #[serde(rename = "helmReleaseName", skip_serializing_if = "Option::is_none")]
    pub helm_release_name: Option<String>,
    /// Helm: values files relative to `path`, applied in order.
    #[serde(rename = "helmValueFiles", skip_serializing_if = "Option::is_none")]
    pub helm_value_files: Option<Vec<String>>,
    /// Kustomize: image overrides (`name=newName:tag`, `name:tag` or `name@sha256:…`).
    #[serde(rename = "kustomizeImages", skip_serializing_if = "Option::is_none")]
    pub kustomize_images: Option<Vec<String>>,
    /// Directory inside the repository; null is its root.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Directory sources: include subdirectories. Default false.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recurse: Option<bool>,
    /// `owner/name` on the workspace's GitHub; null is the project's repository.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repo: Option<String>,
    /// Branch, tag or commit SHA; null is the repository's default branch.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r#type: Option<SourceType>,
}

/// A human decision requested before a step runs.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Approval {
    /// Policy key of the action.
    #[serde(rename = "actionType")]
    pub action_type: String,
    /// When it was decided.
    #[serde(rename = "decidedAt", skip_serializing_if = "Option::is_none")]
    pub decided_at: Option<DateTime<Utc>>,
    /// Who decided.
    #[serde(rename = "decidedBy", skip_serializing_if = "Option::is_none")]
    pub decided_by: Option<String>,
    /// Execution it gates.
    #[serde(rename = "executionId")]
    pub execution_id: String,
    /// Execution sequence number.
    #[serde(rename = "executionNumber")]
    pub execution_number: i64,
    /// Execution title.
    #[serde(rename = "executionTitle")]
    pub execution_title: String,
    /// Approval id.
    pub id: String,
    /// Note left with the decision.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Policy decision that required the approval.
    #[serde(rename = "policyDecision")]
    pub policy_decision: PolicyDecision,
    /// Project id.
    #[serde(rename = "projectId")]
    pub project_id: String,
    /// Project display name.
    #[serde(rename = "projectName")]
    pub project_name: String,
    /// Why a human is needed.
    pub reason: String,
    /// When it was requested.
    #[serde(rename = "requestedAt")]
    pub requested_at: DateTime<Utc>,
    /// Permissions the step needs.
    #[serde(rename = "requiredPermissions")]
    pub required_permissions: Vec<String>,
    /// Risk of the action.
    pub risk: RiskLevel,
    /// Status.
    pub status: ApprovalStatus,
    /// Step key.
    #[serde(rename = "stepKey")]
    pub step_key: String,
    /// Step title.
    #[serde(rename = "stepTitle")]
    pub step_title: String,
}

string_enum! {
    /// State of an approval request.
    pub enum ApprovalStatus {
        Unspecified = "unspecified",
        Pending = "pending",
        Approved = "approved",
        Rejected = "rejected",
        Expired = "expired",
    }
}

/// A generated file an option would add to the repository (CONTRACT.md §14).
/// Content is complete and ready to commit.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Artifact {
    /// Full file content.
    pub content: String,
    /// `dockerfile`, `yaml`, `hcl`, `bicep`, `json`, `markdown`, `nginx` or `text`.
    pub language: String,
    /// Repository-relative path, e.g. `.github/workflows/deploy.yml`.
    pub path: String,
    /// One sentence: why this file exists.
    pub purpose: String,
    /// True when the repository already has a file at this path.
    #[serde(rename = "replacesExisting")]
    pub replaces_existing: bool,
}

/// One audited action.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AuditEntry {
    /// Dotted action key, e.g. `project.connect`, `approval.decide`, `data.export`.
    pub action: String,
    /// When it happened.
    pub at: DateTime<Utc>,
    /// Free-text detail.
    pub detail: String,
    /// Entity type the action touched.
    pub entity: String,
    /// Entity id, when known.
    #[serde(rename = "entityId")]
    pub entity_id: String,
    /// Entry id.
    pub id: String,
    /// Client address as seen by the gateway.
    pub ip: String,
    /// `x-request-id` of the request.
    #[serde(rename = "requestId")]
    pub request_id: String,
    /// Acting user id, or `system`.
    #[serde(rename = "userId")]
    pub user_id: String,
    /// Acting user's login at the time.
    #[serde(rename = "userLogin")]
    pub user_login: String,
}

/// Body of `POST /executions/{id}/cancel`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CancelExecutionRequest {
    /// Why it was cancelled.
    pub reason: String,
}

/// A file the pull request changes, with its bounded diff.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChangedFile {
    /// Lines added.
    pub additions: i64,
    /// Lines removed.
    pub deletions: i64,
    /// Diff hunks; empty when `truncated`.
    pub hunks: Vec<DiffHunk>,
    /// Language inferred from the path.
    pub language: String,
    /// Path in the head commit.
    pub path: String,
    /// Path before a rename; null otherwise.
    #[serde(rename = "previousPath", skip_serializing_if = "Option::is_none")]
    pub previous_path: Option<String>,
    /// `added` | `modified` | `removed` | `renamed`.
    pub status: String,
    /// The patch was larger than the limit (300 KB across the pull request) and was not read.
    pub truncated: bool,
}

/// A Kubernetes cluster applications deploy to. Its kubeconfig lives in a
/// workspace secret and is never part of this shape.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cluster {
    /// Applications that deploy to it.
    #[serde(rename = "applicationCount")]
    pub application_count: i64,
    /// When it was last reached; null before the first check.
    #[serde(rename = "checkedAt", skip_serializing_if = "Option::is_none")]
    pub checked_at: Option<DateTime<Utc>>,
    /// Context inside the kubeconfig; null uses its current context.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context: Option<String>,
    /// When it was created.
    #[serde(rename = "createdAt")]
    pub created_at: DateTime<Utc>,
    /// Namespace for resources that name none; null when not set.
    #[serde(rename = "defaultNamespace", skip_serializing_if = "Option::is_none")]
    pub default_namespace: Option<String>,
    /// Cluster id.
    pub id: String,
    /// Name of the workspace secret that holds the kubeconfig (never its value).
    #[serde(rename = "kubeconfigSecret")]
    pub kubeconfig_secret: String,
    /// Why it is unreachable, as a sentence; null when it is not.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// Name shown in the workspace.
    pub name: String,
    /// When not empty, SDI only watches and writes these namespaces; empty watches the whole cluster.
    pub namespaces: Vec<String>,
    /// API server URL read from the kubeconfig, for display; null until it was read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server: Option<String>,
    /// Kubernetes version the API server reported; null until it answered.
    #[serde(rename = "serverVersion", skip_serializing_if = "Option::is_none")]
    pub server_version: Option<String>,
    /// Whether the cluster answered the last check.
    pub status: ClusterStatus,
    /// When it last changed.
    #[serde(rename = "updatedAt")]
    pub updated_at: DateTime<Utc>,
}

string_enum! {
    /// Whether the cluster answered the last time SDI reached it.
    pub enum ClusterStatus {
        Connected = "connected",
        Unreachable = "unreachable",
        Unknown = "unknown",
    }
}

/// Body of `POST /projects/{id}/security/dependabot` (admin). At least one
/// of the three must be true.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ConfigureDependabotRequest {
    /// Turn on Dependabot alerts for the repository.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alerts: Option<bool>,
    /// Open a pull request that adds `.github/dependabot.yml`.
    #[serde(rename = "configFile", skip_serializing_if = "Option::is_none")]
    pub config_file: Option<bool>,
    /// Turn on Dependabot security updates (pull requests that fix alerts).
    #[serde(rename = "securityUpdates", skip_serializing_if = "Option::is_none")]
    pub security_updates: Option<bool>,
}

/// Response of `POST /projects/{id}/security/dependabot`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ConfigureDependabotResult {
    /// The execution that turns Dependabot on; changing repository settings pauses it for a timed `repository:admin` grant.
    #[serde(rename = "executionId")]
    pub execution_id: String,
}

/// Body of `POST /projects`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ConnectProjectRequest {
    /// `owner/name` of the repository to connect.
    #[serde(rename = "repoFullName")]
    pub repo_full_name: String,
}

/// A condition agreed during negotiation.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Constraint {
    /// Plain-words description.
    pub description: String,
    /// Stable key.
    pub key: String,
    /// Message that introduced it.
    #[serde(rename = "sourceMessageId")]
    pub source_message_id: String,
}

/// One line of an option's cost model. The lines sum to `estimatedMonthlyCostUsd`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CostLine {
    /// What is billed, e.g. `compute`, `database`, `registry`, `networking`, `ci_minutes`.
    pub item: String,
    /// Monthly cost in USD.
    #[serde(rename = "monthlyUsd")]
    pub monthly_usd: f64,
    /// How the estimate was made.
    pub note: String,
}

/// Body of `POST /decisions`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CreateDecisionRequest {
    /// Who approved it.
    #[serde(rename = "approvedBy", skip_serializing_if = "Option::is_none")]
    pub approved_by: Option<String>,
    /// Project, when tied to one.
    #[serde(rename = "projectId", skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    /// Reasons.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reasons: Option<Vec<String>>,
    /// Scope.
    pub scope: DecisionScope,
    /// The decision itself.
    pub statement: String,
    /// Machine tags, e.g. `cloud:azure`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<String>>,
    /// Title.
    pub title: String,
}

/// Body of `POST /executions`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CreateExecutionRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub adapter: Option<Adapter>,
    /// Files a `repo.open_pull_request` step commits, keyed by repository path.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub artifacts: Option<BTreeMap<String, String>>,
    /// Pattern the plan came from, if any.
    #[serde(rename = "patternId", skip_serializing_if = "Option::is_none")]
    pub pattern_id: Option<String>,
    /// Project to run against.
    #[serde(rename = "projectId")]
    pub project_id: String,
    /// Proposal the plan came from, if any.
    #[serde(rename = "proposalId", skip_serializing_if = "Option::is_none")]
    pub proposal_id: Option<String>,
    /// Plan steps.
    pub steps: Vec<PlanStep>,
    /// Title.
    pub title: String,
}

/// Body of `POST /projects/{id}/releases` (member). Every field is
/// optional: an empty body releases the default branch head.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CreateReleaseRequest {
    /// Commit to release; defaults to the default branch head.
    #[serde(rename = "commitSha", skip_serializing_if = "Option::is_none")]
    pub commit_sha: Option<String>,
    /// `sha256:…`, when the build reported it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub digest: Option<String>,
    /// `host/namespace/name`; defaults to the default registry and the repository name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    /// Image tag; defaults to the short commit SHA.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    /// Version shown to people; defaults to the tag.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

/// Per-workspace data handling (CONTRACT.md §19). Defaults are the most private.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DataControls {
    /// Days audit entries are kept; 0 keeps forever.
    #[serde(rename = "auditRetentionDays")]
    pub audit_retention_days: i64,
    /// `none` (never stored), `session` (per commit, purged after the TTL or on disconnect) or `persistent`.
    #[serde(rename = "codeCache")]
    pub code_cache: String,
    /// Hours a `session` cache entry lives.
    #[serde(rename = "codeCacheTtlHours")]
    pub code_cache_ttl_hours: i64,
    /// Whether source lines may be sent to the model so it can write a fix (CONTRACT.md §19, §23): `off` (default) or `changed_lines` (the lines a finding points at plus a few around them, never a whole file, never a line a secrets rule matched). Only has an effect while `reasoner` is not `off`.
    #[serde(rename = "codeToModel")]
    pub code_to_model: String,
    /// Semantic chunks keep only short excerpts when true.
    #[serde(rename = "minimalChunks")]
    pub minimal_chunks: bool,
    /// `off` or `claude`. Only `claude` with a workspace key sends structured context to the model API.
    pub reasoner: String,
    /// True when a workspace-owned model key is stored.
    #[serde(rename = "reasonerKeyConfigured")]
    pub reasoner_key_configured: bool,
    /// Last characters of the stored key, for recognition.
    #[serde(rename = "reasonerKeyHint", skip_serializing_if = "Option::is_none")]
    pub reasoner_key_hint: Option<String>,
    /// Last change.
    #[serde(rename = "updatedAt")]
    pub updated_at: DateTime<Utc>,
}

/// Shape of the `POST /workspaces/{id}/data/export` body (documented; the
/// response is streamed as one JSON object of this form).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DataExport {
    /// Every audit entry.
    pub audit: Vec<AuditEntry>,
    #[serde(rename = "dataControls", skip_serializing_if = "Option::is_none")]
    pub data_controls: Option<DataControls>,
    /// Services that could not contribute, by name.
    pub errors: BTreeMap<String, String>,
    /// Execution rows by entity (executions, steps, approvals, registries, environments, releases, deployment runs, ...).
    pub execution: BTreeMap<String, Vec<Value>>,
    /// When the export was produced.
    #[serde(rename = "exportedAt")]
    pub exported_at: DateTime<Utc>,
    /// Intelligence rows by entity (proposals, decisions, documents, diagrams, ...).
    pub intelligence: BTreeMap<String, Vec<Value>>,
    /// Knowledge rows by entity (projects, facts, graph, ...).
    pub knowledge: BTreeMap<String, Vec<Value>>,
    /// Members at export time.
    pub members: Vec<Member>,
    /// Names of the workspace's secrets. Values are never exported.
    pub secrets: Vec<String>,
    /// The workspace.
    pub workspace: Workspace,
}

/// Body of `POST /approvals/{id}/decide`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DecideApprovalRequest {
    /// True approves, false rejects.
    pub approve: bool,
    /// Who decided.
    #[serde(rename = "decidedBy", skip_serializing_if = "Option::is_none")]
    pub decided_by: Option<String>,
    /// Optional note.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Body of `POST /findings/{id}/decide`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DecideFindingRequest {
    /// `accepted` or `dismissed`.
    pub decision: FindingDecision,
    /// Why, in a sentence.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// A remembered decision with provenance.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Decision {
    /// Who approved it.
    #[serde(rename = "approvedBy")]
    pub approved_by: String,
    /// When it was recorded.
    #[serde(rename = "createdAt")]
    pub created_at: DateTime<Utc>,
    /// Decision id.
    pub id: String,
    /// Project, when tied to one.
    #[serde(rename = "projectId", skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    /// Proposal it came from, if any.
    #[serde(rename = "proposalId", skip_serializing_if = "Option::is_none")]
    pub proposal_id: Option<String>,
    /// Reasons given.
    pub reasons: Vec<String>,
    /// Scope.
    pub scope: DecisionScope,
    /// Source.
    pub source: DecisionSource,
    /// The decision itself.
    pub statement: String,
    /// Status.
    pub status: DecisionStatus,
    /// When it was superseded.
    #[serde(rename = "supersededAt", skip_serializing_if = "Option::is_none")]
    pub superseded_at: Option<DateTime<Utc>>,
    /// Decision that replaced it.
    #[serde(rename = "supersededBy", skip_serializing_if = "Option::is_none")]
    pub superseded_by: Option<String>,
    /// Machine tags the ranker matches on, e.g. `cloud:azure`.
    pub tags: Vec<String>,
    /// Title.
    pub title: String,
}

string_enum! {
    /// How widely a decision applies.
    pub enum DecisionScope {
        Unspecified = "unspecified",
        Project = "project",
        Team = "team",
        Department = "department",
        Organization = "organization",
    }
}

string_enum! {
    /// How a decision was recorded.
    pub enum DecisionSource {
        Unspecified = "unspecified",
        Manual = "manual",
        Negotiation = "negotiation",
        ProposalAccepted = "proposal_accepted",
        QuestionAnswered = "question_answered",
    }
}

string_enum! {
    /// Whether a decision is still in force.
    pub enum DecisionStatus {
        Unspecified = "unspecified",
        Active = "active",
        Superseded = "superseded",
    }
}

/// Response of `DELETE /applications/{id}`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeletedApplication {
    /// Resources deleted from the cluster; 0 unless `cascade` was asked.
    #[serde(rename = "deletedResources")]
    pub deleted_resources: i64,
}

/// The files that wire a project's CI to its registry and its
/// environments' deployers, generated from facts (CONTRACT.md §14, §22).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeliveryArtifacts {
    /// The files, complete and ready to commit.
    pub artifacts: Vec<Artifact>,
    /// Plain sentences: what each file does and what must be configured.
    pub notes: Vec<String>,
    /// Secret names the generated files reference.
    #[serde(rename = "requiredSecrets")]
    pub required_secrets: Vec<String>,
}

/// Environments in order, what runs in each, and what could be promoted next.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeliveryPipeline {
    /// Deployment runs started in the last 30 days.
    pub deployments30d: i64,
    /// Runs behind `successRate`: finished in the last 30 days. A paused run
    /// is not finished, so a rate over zero runs means "no data yet".
    #[serde(rename = "finishedRuns30d")]
    pub finished_runs30d: i64,
    /// Median seconds from a release being created to the last stage succeeding (0 when nothing got there).
    #[serde(rename = "leadTimeSeconds")]
    pub lead_time_seconds: i64,
    /// Project.
    #[serde(rename = "projectId")]
    pub project_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub registry: Option<Registry>,
    /// Stages in promotion order.
    pub stages: Vec<PipelineStage>,
    /// 0.0 – 1.0 over deployment runs that finished in the last 30 days.
    #[serde(rename = "successRate")]
    pub success_rate: f64,
}

/// Counters of the execution store.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeliveryStats {
    /// Approvals waiting for a decision.
    #[serde(rename = "approvalsPending")]
    pub approvals_pending: i64,
    /// Mean duration in seconds.
    #[serde(rename = "avgDurationSeconds")]
    pub avg_duration_seconds: i64,
    /// Executions currently running or waiting.
    #[serde(rename = "executionsActive")]
    pub executions_active: i64,
    /// Failed executions.
    #[serde(rename = "executionsFailed")]
    pub executions_failed: i64,
    /// Executions paused on a failure.
    #[serde(rename = "executionsPaused")]
    pub executions_paused: i64,
    /// Succeeded executions.
    #[serde(rename = "executionsSucceeded")]
    pub executions_succeeded: i64,
    /// Executions in total.
    #[serde(rename = "executionsTotal")]
    pub executions_total: i64,
    /// Failures resolved by replanning.
    #[serde(rename = "failuresRecovered")]
    pub failures_recovered: i64,
    /// Steps executed in total.
    #[serde(rename = "stepsExecuted")]
    pub steps_executed: i64,
    /// 0.0 – 1.0 over finished executions.
    #[serde(rename = "successRate")]
    pub success_rate: f64,
}

/// Whether Dependabot is configured.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DependabotStatus {
    /// Path of the config file.
    #[serde(rename = "configPath")]
    pub config_path: String,
    /// True when a Dependabot config exists.
    pub configured: bool,
    /// Ecosystems it updates.
    pub ecosystems: Vec<String>,
    /// Open Dependabot pull requests.
    #[serde(rename = "openPullRequests")]
    pub open_pull_requests: i64,
}

/// Response of `GET /projects/{id}/dependencies`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DependenciesResponse {
    /// Counts per ecosystem.
    #[serde(rename = "byEcosystem")]
    pub by_ecosystem: Vec<EcosystemCount>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dependabot: Option<DependabotStatus>,
    /// Every dependency.
    pub dependencies: Vec<Dependency>,
}

/// One declared dependency.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dependency {
    /// Ecosystem: `npm`, `cargo`, `pip`, `go`, `maven`, `docker`, `github_actions`, ...
    pub ecosystem: String,
    /// Dependency id.
    pub id: String,
    /// Manifest it was read from.
    #[serde(rename = "manifestPath")]
    pub manifest_path: String,
    /// Package name.
    pub name: String,
    /// Project it belongs to.
    #[serde(rename = "projectId")]
    pub project_id: String,
    /// `runtime`, `dev` or `build`.
    pub scope: String,
    /// Declared version or requirement.
    pub version: String,
}

/// One deployment observed at the provider.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Deployment {
    /// Commit deployed.
    #[serde(rename = "commitSha")]
    pub commit_sha: String,
    /// When it was created.
    #[serde(rename = "createdAt")]
    pub created_at: DateTime<Utc>,
    /// Who created it.
    pub creator: String,
    /// Description.
    pub description: String,
    /// Target environment.
    pub environment: String,
    /// Deployment id.
    pub id: String,
    /// Project it belongs to.
    #[serde(rename = "projectId")]
    pub project_id: String,
    /// Git ref deployed.
    pub r#ref: String,
    /// `github_deployment` or `workflow_run`.
    pub source: String,
    /// Outcome.
    pub status: DeploymentStatus,
    /// Environment or log URL.
    pub url: String,
}

/// A release going to an environment, backed by a gated execution.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeploymentRun {
    /// When it started.
    #[serde(rename = "createdAt")]
    pub created_at: DateTime<Utc>,
    /// Seconds from start to end (to now while it is open).
    #[serde(rename = "durationSeconds")]
    pub duration_seconds: i64,
    /// Environment it deploys to.
    #[serde(rename = "environmentId")]
    pub environment_id: String,
    /// Environment name when the run started.
    #[serde(rename = "environmentName")]
    pub environment_name: String,
    /// The execution that carries the steps, approvals and logs.
    #[serde(rename = "executionId")]
    pub execution_id: String,
    /// Workflow run, pull request or build URL at the deployer; null until the deployer reported one.
    #[serde(rename = "externalUrl", skip_serializing_if = "Option::is_none")]
    pub external_url: Option<String>,
    /// When it ended; null while it is open.
    #[serde(rename = "finishedAt", skip_serializing_if = "Option::is_none")]
    pub finished_at: Option<DateTime<Utc>>,
    /// Run id.
    pub id: String,
    /// `promote` or `rollback`.
    pub kind: String,
    /// What the environment ran when the run started.
    #[serde(rename = "previousReleaseId", skip_serializing_if = "Option::is_none")]
    pub previous_release_id: Option<String>,
    /// Project it belongs to.
    #[serde(rename = "projectId")]
    pub project_id: String,
    /// Release it deploys.
    #[serde(rename = "releaseId")]
    pub release_id: String,
    /// Release version when the run started.
    #[serde(rename = "releaseVersion")]
    pub release_version: String,
    /// Who started it (`system` for automatic promotions).
    #[serde(rename = "startedBy", skip_serializing_if = "Option::is_none")]
    pub started_by: Option<String>,
    /// Status.
    pub status: DeploymentRunStatus,
}

string_enum! {
    /// Where a deployment run stands. Derived from the execution that
    /// carries it: `failed` with `finishedAt: null` is a run paused on a
    /// failure that still waits for a remediation.
    pub enum DeploymentRunStatus {
        Unspecified = "unspecified",
        Pending = "pending",
        AwaitingApproval = "awaiting_approval",
        Deploying = "deploying",
        Verifying = "verifying",
        Succeeded = "succeeded",
        Failed = "failed",
        Cancelled = "cancelled",
    }
}

/// Aggregate over the listed deployments.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeploymentStats {
    /// Failed.
    pub failed: i64,
    /// Succeeded.
    pub succeeded: i64,
    /// 0.0 – 1.0 over finished deployments.
    #[serde(rename = "successRate")]
    pub success_rate: f64,
    /// Deployments counted.
    pub total: i64,
}

string_enum! {
    /// Outcome of a deployment.
    pub enum DeploymentStatus {
        Unspecified = "unspecified",
        Pending = "pending",
        InProgress = "in_progress",
        Succeeded = "succeeded",
        Failed = "failed",
        Inactive = "inactive",
    }
}

/// Response of `GET /projects/{id}/deployments`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeploymentsResponse {
    /// Deployments, newest first.
    pub deployments: Vec<Deployment>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stats: Option<DeploymentStats>,
}

/// The desktop app's own session.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DesktopSession {
    /// When it ends unless it is revoked before.
    #[serde(rename = "expiresAt")]
    pub expires_at: DateTime<Utc>,
    /// Sent back as the `sdi_session` cookie on every request.
    pub token: String,
}

/// A generated or edited diagram.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Diagram {
    /// Commit the diagram was generated from.
    #[serde(rename = "commitSha")]
    pub commit_sha: String,
    /// When it was generated.
    #[serde(rename = "createdAt")]
    pub created_at: DateTime<Utc>,
    /// 60–150 words: what the diagram shows and its evidence limits.
    pub explanation: String,
    /// Diagram id.
    pub id: String,
    /// Kind.
    pub kind: DiagramKind,
    /// Mermaid rendered from the spec, or the user's edited source. `null` in list responses.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mermaid: Option<String>,
    /// Project it belongs to.
    #[serde(rename = "projectId")]
    pub project_id: String,
    /// `heuristic` | `claude`.
    pub reasoner: String,
    /// Bumped on every edit.
    pub revision: i64,
    /// `generated` | `edited` | `mermaid` (the Mermaid source is authoritative).
    pub source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spec: Option<DiagramSpec>,
    /// Title.
    pub title: String,
    /// When it was last edited.
    #[serde(rename = "updatedAt")]
    pub updated_at: DateTime<Utc>,
}

/// A relationship between two nodes.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DiagramEdge {
    /// Inferred rather than observed; drawn dashed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dashed: Option<bool>,
    /// File that shows the relationship; empty when inferred.
    #[serde(rename = "evidencePath", skip_serializing_if = "Option::is_none")]
    pub evidence_path: Option<String>,
    /// Edge id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// 1–3 words, e.g. "calls", "reads", "publishes".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Source node id.
    pub source: String,
    /// `call` | `data` | `async` | `returns` | `contains`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    /// Target node id.
    pub target: String,
}

/// A tinted region of related nodes.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DiagramGroup {
    /// Longer description.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Group id, unique within the diagram.
    pub id: String,
    /// Label.
    pub label: String,
    /// Repository directory the group stands for, when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

string_enum! {
    /// What a diagram shows.
    pub enum DiagramKind {
        Unspecified = "unspecified",
        Architecture = "architecture",
        HighLevel = "high_level",
        DataFlow = "data_flow",
        Deployment = "deployment",
        Dependency = "dependency",
        Sequence = "sequence",
        ModuleMap = "module_map",
        DbSchema = "db_schema",
        Custom = "custom",
    }
}

/// One component on the diagram.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DiagramNode {
    /// Short type caption under the label, e.g. "axum", "PostgreSQL".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub caption: Option<String>,
    /// Longer description.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Group the node sits in; empty for none.
    #[serde(rename = "groupId", skip_serializing_if = "Option::is_none")]
    pub group_id: Option<String>,
    /// Node id, unique within the diagram.
    pub id: String,
    /// `actor` | `service` | `module` | `ui` | `datastore` | `queue` | `external` | `infra` | `job`.
    pub kind: String,
    /// 2–4 word label.
    pub label: String,
    /// Repository path the node stands for; the code browser opens it. Empty for actors and external systems.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

/// The diagram's groups, nodes and edges: the single source of truth for rendering.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DiagramSpec {
    /// `LR` or `TB`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub direction: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edges: Option<Vec<DiagramEdge>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub groups: Option<Vec<DiagramGroup>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nodes: Option<Vec<DiagramNode>>,
}

/// One `@@` section of a unified diff.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DiffHunk {
    /// Diff lines including their leading ` `, `+` or `-`.
    pub lines: Vec<String>,
    /// Lines of the hunk in the new file.
    #[serde(rename = "newLines")]
    pub new_lines: i64,
    /// First line of the hunk in the new file.
    #[serde(rename = "newStart")]
    pub new_start: i64,
    /// Lines of the hunk in the old file.
    #[serde(rename = "oldLines")]
    pub old_lines: i64,
    /// First line of the hunk in the old file.
    #[serde(rename = "oldStart")]
    pub old_start: i64,
}

/// A document generated from the knowledge model.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Document {
    /// Commit it was generated from.
    #[serde(rename = "commitSha")]
    pub commit_sha: String,
    /// Number of facts used.
    #[serde(rename = "factsUsed")]
    pub facts_used: i64,
    /// When it was generated.
    #[serde(rename = "generatedAt")]
    pub generated_at: DateTime<Utc>,
    /// Document id.
    pub id: String,
    /// Kind.
    pub kind: DocumentKind,
    /// Markdown body. Empty in list responses.
    pub markdown: String,
    /// Project it belongs to.
    #[serde(rename = "projectId")]
    pub project_id: String,
    /// Title.
    pub title: String,
}

string_enum! {
    /// What a generated document is.
    pub enum DocumentKind {
        Unspecified = "unspecified",
        Readme = "readme",
        Architecture = "architecture",
        DeploymentGuide = "deployment_guide",
        Runbook = "runbook",
        Adr = "adr",
        UatPlan = "uat_plan",
        ExecutiveReport = "executive_report",
        EngineeringReport = "engineering_report",
    }
}

/// Dependency count per ecosystem.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EcosystemCount {
    /// Number of dependencies.
    pub count: i64,
    /// Ecosystem name.
    pub ecosystem: String,
}

/// A place a release runs, and how it gets there.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Environment {
    /// Promote here automatically when the previous stage succeeds (still gated).
    #[serde(rename = "autoPromote")]
    pub auto_promote: bool,
    /// Deployer settings; keys per kind in CONTRACT.md §22. Secrets are named, never held.
    pub config: BTreeMap<String, String>,
    /// When it was created.
    #[serde(rename = "createdAt")]
    pub created_at: DateTime<Utc>,
    /// The release that runs there now; null before the first successful deployment.
    #[serde(rename = "currentReleaseId", skip_serializing_if = "Option::is_none")]
    pub current_release_id: Option<String>,
    /// Path polled on `url` after a deploy; null when not configured.
    #[serde(rename = "healthPath", skip_serializing_if = "Option::is_none")]
    pub health_path: Option<String>,
    /// Environment id.
    pub id: String,
    /// Deployer: `github_actions`, `gitops_flux`, `gitops_argocd`, `jenkins`, `azure_devops`, `webhook` or `docker_local`.
    pub kind: String,
    /// Name, unique within the project.
    pub name: String,
    /// Promotion order, 0 first.
    pub position: i64,
    /// Project it belongs to.
    #[serde(rename = "projectId")]
    pub project_id: String,
    /// Production semantics: `deploy.production` policy (approval always required).
    pub protected: bool,
    /// Registry its images come from; null uses the workspace default.
    #[serde(rename = "registryId", skip_serializing_if = "Option::is_none")]
    pub registry_id: Option<String>,
    /// `ui`, or `config` when declared in `.sdi.yml` (read-only here).
    pub source: String,
    /// When it last changed.
    #[serde(rename = "updatedAt")]
    pub updated_at: DateTime<Utc>,
    /// Where the environment is reachable; null when not configured.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// Body of every non-2xx response.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ErrorBody {
    /// Stable machine code, e.g. `not_found`, `invalid_argument`, `unavailable`.
    pub code: String,
    /// Human-readable explanation safe to show in the UI.
    pub message: String,
}

string_enum! {
    /// What an execution event records.
    pub enum EventType {
        Unspecified = "unspecified",
        StateChanged = "state_changed",
        PolicyChecked = "policy_checked",
        PermissionChecked = "permission_checked",
        PermissionDenied = "permission_denied",
        ApprovalRequested = "approval_requested",
        ApprovalDecided = "approval_decided",
        StepStarted = "step_started",
        StepSucceeded = "step_succeeded",
        StepFailed = "step_failed",
        StepBlocked = "step_blocked",
        Checkpoint = "checkpoint",
        Diagnosis = "diagnosis",
        Replanned = "replanned",
        Log = "log",
    }
}

/// Why the engine believes something.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Evidence {
    /// Detail text.
    pub detail: String,
    /// Kind of object referenced.
    pub kind: EvidenceKind,
    /// Short label.
    pub label: String,
    /// Id of the referenced object.
    #[serde(rename = "refId")]
    pub ref_id: String,
}

string_enum! {
    /// Where a piece of evidence points.
    pub enum EvidenceKind {
        Unspecified = "unspecified",
        Fact = "fact",
        Pattern = "pattern",
        Decision = "decision",
        DeliveryHistory = "delivery_history",
        SimilarProject = "similar_project",
        Policy = "policy",
        Answer = "answer",
    }
}

/// A plan being run as a DAG, one action at a time.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Execution {
    /// Adapter in use; `simulated` is a dry run.
    pub adapter: String,
    /// When it was created.
    #[serde(rename = "createdAt")]
    pub created_at: DateTime<Utc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failure: Option<Failure>,
    /// When it reached a terminal state.
    #[serde(rename = "finishedAt", skip_serializing_if = "Option::is_none")]
    pub finished_at: Option<DateTime<Utc>>,
    /// Execution id.
    pub id: String,
    /// Identity actions run as.
    #[serde(rename = "identityId")]
    pub identity_id: String,
    /// Key of the last checkpointed step.
    #[serde(rename = "lastCheckpoint", skip_serializing_if = "Option::is_none")]
    pub last_checkpoint: Option<String>,
    /// Human-friendly sequence number.
    pub number: i64,
    /// Things the run produced: `pull_request_url`, `image`, `container_url`, `workdir`.
    pub outputs: BTreeMap<String, String>,
    /// Pattern it came from, if any.
    #[serde(rename = "patternId", skip_serializing_if = "Option::is_none")]
    pub pattern_id: Option<String>,
    /// Project it belongs to.
    #[serde(rename = "projectId")]
    pub project_id: String,
    /// Project display name.
    #[serde(rename = "projectName")]
    pub project_name: String,
    /// Proposal it came from, if any.
    #[serde(rename = "proposalId", skip_serializing_if = "Option::is_none")]
    pub proposal_id: Option<String>,
    /// Bumped on every replan.
    pub revision: i64,
    /// When it started running.
    #[serde(rename = "startedAt", skip_serializing_if = "Option::is_none")]
    pub started_at: Option<DateTime<Utc>>,
    /// Status.
    pub status: ExecutionStatus,
    /// Steps in plan order.
    pub steps: Vec<Step>,
    /// Title.
    pub title: String,
    /// When it last changed.
    #[serde(rename = "updatedAt")]
    pub updated_at: DateTime<Utc>,
}

/// One entry of the execution event log.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExecutionEvent {
    /// When it happened.
    pub at: DateTime<Utc>,
    /// Extra data.
    pub data: BTreeMap<String, String>,
    /// Execution it belongs to.
    #[serde(rename = "executionId")]
    pub execution_id: String,
    /// Message.
    pub message: String,
    /// Monotonic per execution; use it to resume a watch.
    pub seq: i64,
    /// Execution status after this event.
    pub status: ExecutionStatus,
    /// Step involved, if any.
    #[serde(rename = "stepKey", skip_serializing_if = "Option::is_none")]
    pub step_key: Option<String>,
    /// Event type.
    pub r#type: EventType,
}

string_enum! {
    /// State of the execution state machine (CONTRACT.md §7).
    pub enum ExecutionStatus {
        Unspecified = "unspecified",
        Planning = "planning",
        WaitingForApproval = "waiting_for_approval",
        Authorized = "authorized",
        Executing = "executing",
        Verifying = "verifying",
        Paused = "paused",
        Diagnosing = "diagnosing",
        Replanning = "replanning",
        Succeeded = "succeeded",
        Failed = "failed",
        Cancelled = "cancelled",
    }
}

/// Something known about a project, with its evidence.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fact {
    /// Category.
    pub category: FactCategory,
    /// Confidence 0.0 – 1.0; detected facts are 1.0.
    pub confidence: f64,
    /// When the fact was recorded.
    #[serde(rename = "detectedAt")]
    pub detected_at: DateTime<Utc>,
    /// Short excerpt that proves the fact.
    pub evidence: String,
    /// Fact id.
    pub id: String,
    /// Stable machine key, e.g. `framework:react`.
    pub key: String,
    /// Detected or inferred.
    pub kind: FactKind,
    /// Human label.
    pub label: String,
    /// Project the fact belongs to.
    #[serde(rename = "projectId")]
    pub project_id: String,
    /// Repository path the fact came from.
    #[serde(rename = "sourcePath")]
    pub source_path: String,
    /// Value, e.g. a version or a path.
    pub value: String,
}

string_enum! {
    /// Area a fact belongs to.
    pub enum FactCategory {
        Unspecified = "unspecified",
        Repository = "repository",
        Language = "language",
        Framework = "framework",
        Datastore = "datastore",
        Container = "container",
        CiCd = "ci_cd",
        Iac = "iac",
        Cloud = "cloud",
        Testing = "testing",
        Dependency = "dependency",
        Security = "security",
        Documentation = "documentation",
        Deployment = "deployment",
        Migration = "migration",
        Runtime = "runtime",
        Configuration = "configuration",
    }
}

string_enum! {
    /// Detected facts are read from the repository; inferred facts are conclusions
    /// drawn from them; configured facts were declared in `.sdi.yml` (CONTRACT.md §12).
    pub enum FactKind {
        Unspecified = "unspecified",
        Detected = "detected",
        Inferred = "inferred",
        Configured = "configured",
    }
}

/// Why an execution is paused.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Failure {
    /// Step keys that cannot run until this is resolved.
    #[serde(rename = "blockedSteps")]
    pub blocked_steps: Vec<String>,
    /// Failure code (CONTRACT.md §5.5), e.g. `PERMISSION_DENIED`.
    pub code: String,
    /// Diagnosis in plain words.
    pub diagnosis: String,
    /// Message.
    pub message: String,
    /// Permissions the identity was missing, for `PERMISSION_DENIED`.
    #[serde(rename = "missingPermissions")]
    pub missing_permissions: Vec<String>,
    /// When it happened.
    #[serde(rename = "occurredAt")]
    pub occurred_at: DateTime<Utc>,
    /// Remediation options.
    pub options: Vec<RemediationOption>,
    /// Raw tool or provider output.
    #[serde(rename = "rawOutput")]
    pub raw_output: String,
    /// Step that failed.
    #[serde(rename = "stepKey")]
    pub step_key: String,
}

/// Dry-run only: make one step fail on purpose.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FaultInjection {
    /// Failure code to raise (CONTRACT.md §5.5).
    pub code: String,
    /// Step to fail.
    #[serde(rename = "stepKey")]
    pub step_key: String,
}

/// One analyzer finding.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Finding {
    /// The model can be asked to draft a fix (`POST /findings/{id}/draft-fix`): the finding has no replacement yet (none, or only an example), points at lines of a text file and is not about a secret or a workflow file.
    #[serde(rename = "canDraftFix")]
    pub can_draft_fix: bool,
    /// `secrets` | `security` | `dependencies` | `docker` | `ci` | `iac` | `tests` | `docs` | `correctness` | `maturity`.
    pub category: String,
    /// When.
    #[serde(rename = "decidedAt", skip_serializing_if = "Option::is_none")]
    pub decided_at: Option<DateTime<Utc>>,
    /// Who decided.
    #[serde(rename = "decidedBy", skip_serializing_if = "Option::is_none")]
    pub decided_by: Option<String>,
    /// The human's verdict.
    pub decision: FindingDecision,
    /// Note left with the decision.
    #[serde(rename = "decisionNote", skip_serializing_if = "Option::is_none")]
    pub decision_note: Option<String>,
    /// Markdown: the evidence and the fix.
    pub detail: String,
    /// Last line of the range; equals `line` for a single line.
    #[serde(rename = "endLine")]
    pub end_line: i64,
    /// The fix execution that carries this suggestion, once one was requested; null until then.
    #[serde(rename = "fixExecutionId", skip_serializing_if = "Option::is_none")]
    pub fix_execution_id: Option<String>,
    /// Finding id.
    pub id: String,
    /// Line in the new file; 0 for a file-level finding.
    pub line: i64,
    /// File the finding points at.
    pub path: String,
    /// Review it belongs to.
    #[serde(rename = "reviewId")]
    pub review_id: String,
    /// Rule id, e.g. `secrets.aws_key`.
    pub rule: String,
    /// Severity.
    pub severity: FindingSeverity,
    /// Code that goes with the finding; null when there is none. `suggestionSource` says what it is: with `rule` or `model` it is the exact replacement for lines `line..=endLine` (a GitHub suggestion when published, and what apply-fixes commits once the finding is accepted); with `example` it is an illustration to adapt by hand and is never committed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggestion: Option<String>,
    /// What `suggestion` is: `rule` (the analyzer's exact replacement for the lines), `model` (a replacement the workspace's model drafted on request) or `example` (the analyzer's illustration to adapt by hand: shown, never committed by apply-fixes); null when there is no suggestion.
    #[serde(rename = "suggestionSource", skip_serializing_if = "Option::is_none")]
    pub suggestion_source: Option<String>,
    /// Short title.
    pub title: String,
}

string_enum! {
    /// The human's verdict on a finding.
    pub enum FindingDecision {
        Unspecified = "unspecified",
        Pending = "pending",
        Accepted = "accepted",
        Dismissed = "dismissed",
    }
}

string_enum! {
    /// How much a finding matters.
    pub enum FindingSeverity {
        Unspecified = "unspecified",
        Info = "info",
        Low = "low",
        Medium = "medium",
        High = "high",
        Critical = "critical",
    }
}

/// Body of `POST /projects/{id}/diagrams`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GenerateDiagramRequest {
    /// Kind of diagram to build.
    pub kind: DiagramKind,
    /// Free text for `custom` (a prompt, or Mermaid source to import), or a focus hint for other kinds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
}

/// Body of `POST /projects/{id}/documents`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GenerateDocumentRequest {
    /// Kind of document to generate.
    pub kind: DocumentKind,
}

/// Body of `POST /proposals`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GenerateProposalRequest {
    /// Monthly budget in USD; becomes the `budget_monthly_usd` constraint (CONTRACT.md §6).
    /// Unset or 0 means no budget beyond what `.sdi.yml` declares.
    #[serde(rename = "budgetMonthlyUsd", skip_serializing_if = "Option::is_none")]
    pub budget_monthly_usd: Option<f64>,
    /// What to propose.
    pub kind: ProposalKind,
    /// Project to propose for.
    #[serde(rename = "projectId")]
    pub project_id: String,
    /// Free-text request, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
}

/// The GitHub account behind the configured token.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GithubAccount {
    /// Avatar image URL.
    #[serde(rename = "avatarUrl")]
    pub avatar_url: String,
    /// Set when the token is missing or GitHub rejected it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Profile page URL.
    #[serde(rename = "htmlUrl")]
    pub html_url: String,
    /// GitHub login.
    pub login: String,
    /// Display name, when set on the profile.
    pub name: String,
    /// Number of private repositories visible to the token.
    #[serde(rename = "privateRepos")]
    pub private_repos: i64,
    /// Number of public repositories.
    #[serde(rename = "publicRepos")]
    pub public_repos: i64,
    /// OAuth scopes granted to the token.
    pub scopes: Vec<String>,
    /// False when no token is configured; the other fields are then empty.
    #[serde(rename = "tokenConfigured")]
    pub token_configured: bool,
}

/// A repository the token can see.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GithubRepo {
    /// True when archived.
    pub archived: bool,
    /// Default branch, e.g. `main`.
    #[serde(rename = "defaultBranch")]
    pub default_branch: String,
    /// Repository description.
    pub description: String,
    /// True when the repository is a fork.
    pub fork: bool,
    /// `owner/name`.
    #[serde(rename = "fullName")]
    pub full_name: String,
    /// Repository page URL.
    #[serde(rename = "htmlUrl")]
    pub html_url: String,
    /// GitHub numeric id.
    pub id: i64,
    /// True for private repositories.
    #[serde(rename = "isPrivate")]
    pub is_private: bool,
    /// Primary language reported by GitHub.
    pub language: String,
    /// Repository name without the owner.
    pub name: String,
    /// Owner login.
    pub owner: String,
    /// Project id when this repository is already connected.
    #[serde(rename = "projectId", skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    /// Last push time.
    #[serde(rename = "pushedAt", skip_serializing_if = "Option::is_none")]
    pub pushed_at: Option<DateTime<Utc>>,
    /// Star count.
    pub stars: i64,
}

/// Body of `POST /identities/{id}/grants`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GrantPermissionRequest {
    /// Permissions to grant.
    pub permissions: Vec<String>,
    /// Lifetime in minutes. Empty or 0 uses the default of 30.
    #[serde(rename = "ttlMinutes", skip_serializing_if = "Option::is_none")]
    pub ttl_minutes: Option<i64>,
}

/// Nodes and edges of one project.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Graph {
    /// All edges.
    pub edges: Vec<GraphEdge>,
    /// All nodes.
    pub nodes: Vec<GraphNode>,
}

/// A temporal edge: `validTo` unset means "still true".
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GraphEdge {
    /// Extra attributes.
    pub attributes: BTreeMap<String, String>,
    /// Relation family.
    pub category: RelationCategory,
    /// Edge id.
    pub id: String,
    /// Project the edge belongs to.
    #[serde(rename = "projectId")]
    pub project_id: String,
    /// Upper snake case verb, e.g. `DEPENDS_ON`.
    pub relation: String,
    /// Source node id.
    #[serde(rename = "sourceId")]
    pub source_id: String,
    /// Target node id.
    #[serde(rename = "targetId")]
    pub target_id: String,
    /// Since when the relation holds.
    #[serde(rename = "validFrom", skip_serializing_if = "Option::is_none")]
    pub valid_from: Option<DateTime<Utc>>,
    /// When it stopped holding; null while current.
    #[serde(rename = "validTo", skip_serializing_if = "Option::is_none")]
    pub valid_to: Option<DateTime<Utc>>,
}

/// A node of the project knowledge graph.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GraphNode {
    /// Extra attributes.
    pub attributes: BTreeMap<String, String>,
    /// Description.
    pub description: String,
    /// Node id.
    pub id: String,
    /// Stable within a project, e.g. `service:api`.
    pub key: String,
    /// Node kind.
    pub kind: NodeKind,
    /// Human label.
    pub label: String,
    /// Project the node belongs to.
    #[serde(rename = "projectId")]
    pub project_id: String,
    /// Repository path the node came from.
    #[serde(rename = "sourcePath")]
    pub source_path: String,
}

/// One hardening property, REA's evidence model.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HardeningProperty {
    /// The bytes the state was read from, in words.
    pub basis: String,
    /// `observed` (read from the bytes) or `derived` (reasoned from them).
    pub confidence: String,
    /// `pie`, `nx`, `relro`, `stack_protector`, `fortify`, `rpath`, `runpath`, `stripped`.
    pub property: String,
    /// `enabled`, `disabled`, `partial`, `unknown` or `not_applicable`.
    pub state: String,
}

/// Response of `GET /health`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Health {
    /// Always `ok` when the gateway can answer at all.
    pub status: String,
}

string_enum! {
    /// Health from Argo CD's checks; an application's is the worst of its resources'.
    pub enum HealthStatus {
        Healthy = "healthy",
        Progressing = "progressing",
        Degraded = "degraded",
        Suspended = "suspended",
        Missing = "missing",
        Unknown = "unknown",
    }
}

/// One sync that was not a dry run.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HistoryEntry {
    /// Application it belongs to.
    #[serde(rename = "applicationId")]
    pub application_id: String,
    /// True when the sync policy did it, not a person.
    pub automated: bool,
    /// The execution that ran it; null for an automated sync.
    #[serde(rename = "executionId", skip_serializing_if = "Option::is_none")]
    pub execution_id: Option<String>,
    /// When it ended.
    #[serde(rename = "finishedAt")]
    pub finished_at: DateTime<Utc>,
    /// History entry id (what a rollback names).
    pub id: String,
    /// The user id that asked, `system` for an automated sync.
    #[serde(rename = "initiatedBy")]
    pub initiated_by: String,
    /// `sync`, or `rollback` when it synced an earlier entry again.
    pub kind: String,
    /// What happened, as a sentence; null when there is nothing to say.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// `succeeded`, `failed` or `error`.
    pub phase: OperationPhase,
    /// The commit that was synced.
    pub revision: String,
    /// The source as it was synced; a rollback syncs it again.
    pub source: ApplicationSource,
    /// When it started.
    #[serde(rename = "startedAt")]
    pub started_at: DateTime<Utc>,
}

/// The scoped identity actions run as. Never an administrator.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Identity {
    /// Description.
    pub description: String,
    /// Permissions currently held.
    pub grants: Vec<PermissionGrant>,
    /// Identity id.
    pub id: String,
    /// `simulated`, `github` or `cloud`.
    pub kind: String,
    /// Name.
    pub name: String,
}

/// What a change to one node would touch.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ImpactAnalysis {
    /// Reached nodes, nearest first.
    pub impacted: Vec<ImpactedNode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin: Option<GraphNode>,
    /// Plain-words summary.
    pub summary: String,
}

/// A node reached from the origin.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ImpactedNode {
    /// Hops from the origin.
    pub distance: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node: Option<GraphNode>,
    /// Relations walked from the origin to reach this node.
    pub via: Vec<String>,
}

/// One ELF executable or shared object.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct InspectedBinary {
    /// Written by the team (not the distribution's, not a third-party package's).
    pub application: bool,
    /// 32 or 64.
    pub bits: i64,
    /// GNU build-id, hex.
    #[serde(rename = "buildId", skip_serializing_if = "Option::is_none")]
    pub build_id: Option<String>,
    /// Selected build settings (`vcs.revision`, `vcs.modified`, `CGO_ENABLED`, …).
    #[serde(rename = "buildSettings", skip_serializing_if = "Option::is_none")]
    pub build_settings: Option<BTreeMap<String, String>>,
    /// Dependencies embedded in the binary.
    #[serde(rename = "dependencyCount")]
    pub dependency_count: i64,
    /// The binary carries its own dependency list (Go build info, cargo-auditable).
    #[serde(rename = "embeddedDependencies", skip_serializing_if = "Option::is_none")]
    pub embedded_dependencies: Option<bool>,
    /// `elf`.
    pub format: String,
    /// Hardening properties with their state and evidence.
    pub hardening: Vec<HardeningProperty>,
    /// `executable`, `pie_executable`, `static_pie_executable`, `shared_object`.
    pub kind: String,
    /// `go`, `rust` or `native`.
    pub language: String,
    /// `x86_64`, `aarch64`, …
    pub machine: String,
    /// Main module or root crate.
    #[serde(rename = "mainModule", skip_serializing_if = "Option::is_none")]
    pub main_module: Option<String>,
    /// Path in the image.
    pub path: String,
    /// Bytes.
    pub size: i64,
    /// Compiler that built it (`go1.22.5`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub toolchain: Option<String>,
}

/// A package the image ships.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct InspectedComponent {
    /// OSV ecosystem: `Go`, `crates.io`, `npm`, `PyPI`, `Debian:12`, `Alpine:v3.20`, …
    pub ecosystem: String,
    /// Package name.
    pub name: String,
    /// File it was read from.
    pub path: String,
    /// `go-buildinfo`, `go-toolchain`, `cargo-auditable`, `package.json`, `dist-info`, `dpkg`, `apk`.
    pub source: String,
    /// Version as shipped.
    pub version: String,
}

/// One finding of an inspection.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct InspectionFinding {
    /// `observed` or `derived`.
    pub confidence: String,
    /// The evidence.
    pub detail: String,
    /// What would make it go away.
    pub fix: String,
    /// File in the image; empty for image-wide findings.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Stable rule id (`binary.exec_stack`, `dependency.vulnerable`): what `inspect_ignore` names.
    pub rule: String,
    /// `info`, `low`, `medium`, `high` or `critical`.
    pub severity: String,
    /// One line.
    pub title: String,
}

/// `/etc/os-release` of the image.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct InspectionOs {
    /// `debian`, `alpine`, …
    pub id: String,
    /// `Debian GNU/Linux 12 (bookworm)`.
    #[serde(rename = "prettyName")]
    pub pretty_name: String,
    /// `12`, `3.20.3`.
    #[serde(rename = "versionId")]
    pub version_id: String,
}

/// One inspection of one image: what was read, what ships, what was found.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct InspectionReport {
    /// Application binaries and binaries that carry their own dependency list.
    pub binaries: Vec<InspectedBinary>,
    /// Bytes read out of those files.
    #[serde(rename = "bytesRead")]
    pub bytes_read: i64,
    /// Packages the image ships, wherever they were read.
    pub components: Vec<InspectedComponent>,
    /// Digest of the platform manifest that was read.
    pub digest: String,
    /// Files looked at across layers.
    #[serde(rename = "filesSeen")]
    pub files_seen: i64,
    /// Most severe first.
    pub findings: Vec<InspectionFinding>,
    /// `host/namespace/name:tag` as inspected.
    pub image: String,
    /// Layers the image has.
    pub layers: i64,
    /// Layers that were read.
    #[serde(rename = "layersRead")]
    pub layers_read: i64,
    /// What was not read, and why.
    pub limitations: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub os: Option<InspectionOs>,
    /// `linux/amd64`.
    pub platform: String,
    /// Version of this shape.
    pub schema: i64,
    /// External analyzers that ran (the REA CLI).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<InspectionToolRun>>,
}

/// An external analyzer run and what it said.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct InspectionToolRun {
    /// The command (`inspect-binary-hardening`).
    pub command: String,
    /// It exited successfully.
    pub ok: bool,
    /// Binary it ran on.
    pub path: String,
    /// Bounded excerpt of what it printed.
    pub summary: String,
    /// `rea`.
    pub tool: String,
}

/// Response of `GET /github/app/install-url`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct InstallUrl {
    /// Where to send an organisation owner to install the SDI GitHub App.
    pub url: String,
}

/// Ranking defaults and the reasoner, changed from the settings page.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct IntelligenceSettings {
    /// True when `ANTHROPIC_API_KEY` is configured. Read-only.
    #[serde(rename = "apiKeyConfigured")]
    pub api_key_configured: bool,
    /// During a review, ask the model to draft a fix for findings without a mechanical suggestion, at most 10 per review (CONTRACT.md §23). Needs the reasoner and the `codeToModel` data control. Default off.
    #[serde(rename = "autoDraftFixes")]
    pub auto_draft_fixes: bool,
    /// Whose pull requests SDI asks to merge on its own once they are ready: `off` (default) or `dependabot`. The merge still runs as an execution, so the `repo.merge_pull_request` policy decides whether a person approves.
    #[serde(rename = "autoMerge")]
    pub auto_merge: String,
    /// `pull_request` webhooks (opened, synchronize) start a review that stops at `proposed` (CONTRACT.md §20). Default off.
    #[serde(rename = "autoReview")]
    pub auto_review: bool,
    /// Options above this monthly cost lose ranking unless a budget says otherwise.
    #[serde(rename = "costCeilingUsd")]
    pub cost_ceiling_usd: f64,
    #[serde(rename = "defaultWeights", skip_serializing_if = "Option::is_none")]
    pub default_weights: Option<ScoreWeights>,
    /// A merge needs an SDI review of the current head with no undecided finding of severity high or critical. Default on.
    #[serde(rename = "mergeRequiresReview")]
    pub merge_requires_review: bool,
    /// Model used by the `claude` reasoner.
    pub model: String,
    /// Seconds between two looks of the pull request watcher (`SDI_PR_WATCH_SECONDS`); 0 means the operator turned it off. Read-only.
    #[serde(rename = "prWatchIntervalSeconds")]
    pub pr_watch_interval_seconds: i64,
    /// Why the watcher's last look at this workspace failed; null when it worked. Read-only.
    #[serde(rename = "prWatchLastError", skip_serializing_if = "Option::is_none")]
    pub pr_watch_last_error: Option<String>,
    /// When the watcher last looked at this workspace; null before its first look. Read-only.
    #[serde(rename = "prWatchLastRunAt", skip_serializing_if = "Option::is_none")]
    pub pr_watch_last_run_at: Option<DateTime<Utc>>,
    /// `heuristic` or `claude`. `claude` needs `ANTHROPIC_API_KEY` and falls back otherwise.
    pub reasoner: String,
    /// Base URL of an OpenAI-compatible endpoint (e.g. `http://ollama:11434/v1`). Empty reads `LLM_BASE_URL`, else the provider's public endpoint.
    #[serde(rename = "reasonerBaseUrl")]
    pub reasoner_base_url: String,
    /// Tokens (input + output) the workspace may spend per UTC day before the reasoner falls back to the heuristic. Default 200000.
    #[serde(rename = "reasonerDailyTokenCap")]
    pub reasoner_daily_token_cap: i64,
    /// Model name next to provider and base URL (same value as `model`).
    #[serde(rename = "reasonerModel")]
    pub reasoner_model: String,
    /// Which API the reasoner speaks (CONTRACT.md §19): `anthropic` (Messages API) or `openai_compatible` (chat completions: OpenAI, Azure OpenAI, Ollama, vLLM, OpenRouter). Empty reads `LLM_PROVIDER`, else `anthropic`.
    #[serde(rename = "reasonerProvider")]
    pub reasoner_provider: String,
}

/// The `intelligence` part of `PATCH /settings`: every field is optional and
/// unset fields keep their current value. `apiKeyConfigured` and the three
/// `prWatch*` fields are read-only.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct IntelligenceSettingsPatch {
    /// Whether a review drafts fixes with the model on its own.
    #[serde(rename = "autoDraftFixes", skip_serializing_if = "Option::is_none")]
    pub auto_draft_fixes: Option<bool>,
    /// `off` or `dependabot`.
    #[serde(rename = "autoMerge", skip_serializing_if = "Option::is_none")]
    pub auto_merge: Option<String>,
    /// Whether `pull_request` webhooks start a review.
    #[serde(rename = "autoReview", skip_serializing_if = "Option::is_none")]
    pub auto_review: Option<bool>,
    /// Options above this monthly cost lose ranking unless a budget says otherwise.
    #[serde(rename = "costCeilingUsd", skip_serializing_if = "Option::is_none")]
    pub cost_ceiling_usd: Option<f64>,
    #[serde(rename = "defaultWeights", skip_serializing_if = "Option::is_none")]
    pub default_weights: Option<ScoreWeights>,
    /// Whether a merge needs an SDI review of the current head.
    #[serde(rename = "mergeRequiresReview", skip_serializing_if = "Option::is_none")]
    pub merge_requires_review: Option<bool>,
    /// Model used by the `claude` reasoner.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// `heuristic` or `claude`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reasoner: Option<String>,
    /// Base URL of an OpenAI-compatible endpoint.
    #[serde(rename = "reasonerBaseUrl", skip_serializing_if = "Option::is_none")]
    pub reasoner_base_url: Option<String>,
    /// Daily token budget of the reasoner.
    #[serde(rename = "reasonerDailyTokenCap", skip_serializing_if = "Option::is_none")]
    pub reasoner_daily_token_cap: Option<i64>,
    /// Model name for the reasoner.
    #[serde(rename = "reasonerModel", skip_serializing_if = "Option::is_none")]
    pub reasoner_model: Option<String>,
    /// `anthropic` or `openai_compatible`.
    #[serde(rename = "reasonerProvider", skip_serializing_if = "Option::is_none")]
    pub reasoner_provider: Option<String>,
}

/// Counters of the intelligence store.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct IntelligenceStats {
    /// Active decisions.
    #[serde(rename = "decisionsActive")]
    pub decisions_active: i64,
    /// Generated documents.
    pub documents: i64,
    /// Negotiation messages.
    pub messages: i64,
    /// Proposals in total.
    pub proposals: i64,
    /// Accepted proposals.
    #[serde(rename = "proposalsAccepted")]
    pub proposals_accepted: i64,
    /// Proposals still open.
    #[serde(rename = "proposalsOpen")]
    pub proposals_open: i64,
    /// Reasoner calls made today, UTC.
    #[serde(rename = "reasonerCallsToday")]
    pub reasoner_calls_today: i64,
    /// The workspace's daily token budget.
    #[serde(rename = "reasonerDailyTokenCap")]
    pub reasoner_daily_token_cap: i64,
    /// Reasoner tokens (input + output) spent today, UTC (CONTRACT.md §19).
    #[serde(rename = "reasonerTokensToday")]
    pub reasoner_tokens_today: i64,
}

/// One semantic search hit.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KnowledgeHit {
    /// Chunk id.
    pub id: String,
    /// Chunk kind.
    pub kind: KnowledgeKind,
    /// Repository path, when any.
    pub path: String,
    /// Project the chunk belongs to.
    #[serde(rename = "projectId")]
    pub project_id: String,
    /// Project display name.
    #[serde(rename = "projectName")]
    pub project_name: String,
    /// Id of the object the chunk belongs to (pattern id, decision id, ...).
    #[serde(rename = "refId")]
    pub ref_id: String,
    /// Cosine similarity, 0.0 – 1.0.
    pub score: f64,
    /// Matching excerpt.
    pub snippet: String,
    /// Title.
    pub title: String,
}

string_enum! {
    /// What a knowledge chunk was indexed from.
    pub enum KnowledgeKind {
        Unspecified = "unspecified",
        Code = "code",
        Iac = "iac",
        Document = "document",
        CiCd = "ci_cd",
        Architecture = "architecture",
        Pattern = "pattern",
        Decision = "decision",
        Conversation = "conversation",
    }
}

string_enum! {
    /// Who may reuse a piece of knowledge during retrieval.
    pub enum KnowledgeScope {
        Unspecified = "unspecified",
        Private = "private",
        Team = "team",
        Department = "department",
        Organization = "organization",
        PublicTemplate = "public_template",
    }
}

/// Scanner limits, changed from the settings page.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KnowledgeSettings {
    /// GitHub API ETag caching.
    #[serde(rename = "cacheGithub")]
    pub cache_github: bool,
    /// Pipeline runs synced from the provider per refresh.
    #[serde(rename = "pipelineRunsLimit")]
    pub pipeline_runs_limit: i64,
    /// Files fetched concurrently.
    #[serde(rename = "scanConcurrency")]
    pub scan_concurrency: i64,
    /// Maximum size of one analysed file in bytes.
    #[serde(rename = "scanMaxFileBytes")]
    pub scan_max_file_bytes: i64,
    /// Maximum files analysed per scan.
    #[serde(rename = "scanMaxFiles")]
    pub scan_max_files: i64,
}

/// The `knowledge` part of `PATCH /settings`: every field is optional and
/// unset fields keep their current value.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KnowledgeSettingsPatch {
    /// GitHub API ETag caching.
    #[serde(rename = "cacheGithub", skip_serializing_if = "Option::is_none")]
    pub cache_github: Option<bool>,
    /// Pipeline runs synced from the provider per refresh.
    #[serde(rename = "pipelineRunsLimit", skip_serializing_if = "Option::is_none")]
    pub pipeline_runs_limit: Option<i64>,
    /// Files fetched concurrently.
    #[serde(rename = "scanConcurrency", skip_serializing_if = "Option::is_none")]
    pub scan_concurrency: Option<i64>,
    /// Maximum size of one analysed file in bytes.
    #[serde(rename = "scanMaxFileBytes", skip_serializing_if = "Option::is_none")]
    pub scan_max_file_bytes: Option<i64>,
    /// Maximum files analysed per scan.
    #[serde(rename = "scanMaxFiles", skip_serializing_if = "Option::is_none")]
    pub scan_max_files: Option<i64>,
}

/// Counters of the knowledge store.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KnowledgeStats {
    /// Semantic chunks.
    pub chunks: i64,
    /// Graph edges.
    pub edges: i64,
    /// Stored facts.
    pub facts: i64,
    /// Graph nodes.
    pub nodes: i64,
    /// Unanswered questions.
    #[serde(rename = "openQuestions")]
    pub open_questions: i64,
    /// Patterns.
    pub patterns: i64,
    /// Connected projects.
    pub projects: i64,
}

/// The desired state as rendered, `Secret` values masked.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Manifests {
    /// One YAML document per resource, sorted by sync wave then kind order.
    pub manifests: Vec<String>,
    /// The commit that was rendered; null when the service did not say.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
}

/// One of the eight delivery maturity axes (CONTRACT.md §13).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MaturityAxis {
    /// Findings that lowered the score, e.g. `No Dockerfile`.
    pub findings: Vec<String>,
    /// `containerization`, `ci`, `tests`, `iac`, `dependencies`, `docs`, `secrets` or `runtime`.
    pub key: String,
    /// Human label.
    pub label: String,
    /// Pattern ids that would raise this axis, best first.
    #[serde(rename = "recommendedPatterns")]
    pub recommended_patterns: Vec<String>,
    /// 0 – 100.
    pub score: i64,
    /// One-line summary of the axis.
    pub summary: String,
}

/// Delivery maturity of a project, computed from facts only.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MaturityScore {
    /// The eight axes in display order.
    pub axes: Vec<MaturityAxis>,
    /// When it was computed.
    #[serde(rename = "computedAt")]
    pub computed_at: DateTime<Utc>,
    /// Weighted mean of the axes, 0 – 100.
    pub overall: i64,
    /// Project id.
    #[serde(rename = "projectId")]
    pub project_id: String,
    /// `legacy` (< 35), `transitional` (35–69) or `modern` (≥ 70).
    pub stage: String,
}

/// Response of `GET /auth/me`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Me {
    /// The workspace this request was resolved in.
    #[serde(rename = "currentWorkspaceId")]
    pub current_workspace_id: String,
    /// The signed-in user.
    pub user: User,
    /// Every workspace the user can open, personal first.
    pub workspaces: Vec<Workspace>,
}

/// A workspace member as synced from GitHub.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Member {
    /// Role implied by GitHub.
    #[serde(rename = "derivedRole")]
    pub derived_role: Role,
    /// What applies.
    #[serde(rename = "effectiveRole")]
    pub effective_role: Role,
    /// GitHub's view: `owner`, `member` or `outside_collaborator`.
    #[serde(rename = "githubRole")]
    pub github_role: String,
    #[serde(rename = "overrideRole", skip_serializing_if = "Option::is_none")]
    pub override_role: Option<Role>,
    /// Last sync from GitHub.
    #[serde(rename = "syncedAt")]
    pub synced_at: DateTime<Utc>,
    /// SDI teams the member is on (`sdi-admins`, `sdi-approvers`).
    pub teams: Vec<String>,
    /// The member.
    pub user: User,
}

/// Response of `GET /workspaces/{id}/members`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MembersResponse {
    /// Members, by login.
    pub members: Vec<Member>,
    /// When GitHub was last read; null before the first sync.
    #[serde(rename = "syncedAt", skip_serializing_if = "Option::is_none")]
    pub synced_at: Option<DateTime<Utc>>,
}

/// One reason a pull request cannot be merged yet.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MergeBlocker {
    /// `not_open` | `draft` | `conflicts` | `mergeability_unknown` | `checks_failing` | `checks_pending` | `changes_requested` | `blocked_by_github` | `no_review` | `review_outdated` | `review_running` | `findings_undecided` | `merge_in_progress`.
    pub code: String,
    /// A sentence that says what to do about it.
    pub message: String,
}

string_enum! {
    /// How GitHub merges a pull request.
    pub enum MergeMethod {
        Merge = "merge",
        Squash = "squash",
        Rebase = "rebase",
    }
}

/// Body of `POST /projects/{id}/pull-requests/{number}/merge` (approver).
/// The body may be left out altogether.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MergePullRequestRequest {
    /// Delete the head branch after the merge (same-repository branches only). Default false.
    #[serde(rename = "deleteBranch", skip_serializing_if = "Option::is_none")]
    pub delete_branch: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub method: Option<MergeMethod>,
}

/// Whether a pull request can be merged now: GitHub's state read at
/// `checkedAt` plus SDI's own gate (its review of the head commit).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MergeReadiness {
    /// What the repository allows: `merge` | `squash` | `rebase`.
    #[serde(rename = "allowedMethods")]
    pub allowed_methods: Vec<String>,
    /// Approving reviews by people on GitHub, latest verdict per reviewer.
    pub approvals: i64,
    /// The base branch is protected; GitHub enforces its rules at merge time.
    #[serde(rename = "baseProtected")]
    pub base_protected: bool,
    /// Target branch.
    #[serde(rename = "baseRef")]
    pub base_ref: String,
    /// Commits the head is behind its base.
    #[serde(rename = "behindBy")]
    pub behind_by: i64,
    /// What stands in the way, GitHub's reasons first; empty means `canMerge`.
    pub blockers: Vec<MergeBlocker>,
    /// True when nothing blocks the merge.
    #[serde(rename = "canMerge")]
    pub can_merge: bool,
    /// Reviewers on GitHub whose latest verdict requests changes.
    #[serde(rename = "changesRequested")]
    pub changes_requested: i64,
    /// When GitHub was read.
    #[serde(rename = "checkedAt")]
    pub checked_at: DateTime<Utc>,
    /// Checks that failed.
    #[serde(rename = "checksFailed")]
    pub checks_failed: i64,
    /// Checks that passed.
    #[serde(rename = "checksPassed")]
    pub checks_passed: i64,
    /// Checks still queued or running.
    #[serde(rename = "checksPending")]
    pub checks_pending: i64,
    /// Check runs and commit statuses of the head commit, counted together.
    #[serde(rename = "checksTotal")]
    pub checks_total: i64,
    /// Names of the failed checks, at most 20.
    #[serde(rename = "failedChecks")]
    pub failed_checks: Vec<String>,
    /// Source branch.
    #[serde(rename = "headRef")]
    pub head_ref: String,
    /// Head commit the answer is about; a merge is only ever of this commit.
    #[serde(rename = "headSha")]
    pub head_sha: String,
    /// The author is Dependabot.
    #[serde(rename = "isDependabot")]
    pub is_dependabot: bool,
    /// The head branch lives in another repository.
    #[serde(rename = "isFork")]
    pub is_fork: bool,
    /// An open merge execution for this pull request; null when none is running.
    #[serde(rename = "mergeExecutionId", skip_serializing_if = "Option::is_none")]
    pub merge_execution_id: Option<String>,
    /// `mergeable` | `conflicting` | `unknown` (GitHub is still computing it: ask again).
    pub mergeable: String,
    /// GitHub's own word: `clean` | `dirty` | `blocked` | `behind` | `unstable` | `has_hooks` | `draft` | `unknown`.
    #[serde(rename = "mergeableState")]
    pub mergeable_state: String,
    /// Names of the checks still queued or running, at most 20.
    #[serde(rename = "pendingChecks")]
    pub pending_checks: Vec<String>,
    /// GitHub number.
    #[serde(rename = "prNumber")]
    pub pr_number: i64,
    /// Project the pull request belongs to.
    #[serde(rename = "projectId")]
    pub project_id: String,
    /// The SDI review of `headSha`; null when there is none.
    #[serde(rename = "reviewId", skip_serializing_if = "Option::is_none")]
    pub review_id: Option<String>,
    /// That review's status (`context` | `analyzing` | `proposed` | `published` | `failed`); null when there is none.
    #[serde(rename = "reviewStatus", skip_serializing_if = "Option::is_none")]
    pub review_status: Option<String>,
    /// `open` | `closed` | `merged` | `draft`.
    pub state: String,
    /// Title.
    pub title: String,
    /// Findings of severity high or critical nobody decided yet.
    #[serde(rename = "undecidedBlockingFindings")]
    pub undecided_blocking_findings: i64,
}

/// Response of `POST /projects/{id}/pull-requests/{number}/merge`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MergeResult {
    /// The execution that merges the pull request: its steps, its approval (the `repo.merge_pull_request` policy) and its outcome are there.
    #[serde(rename = "executionId")]
    pub execution_id: String,
    /// The readiness the merge was requested on.
    pub readiness: MergeReadiness,
}

/// One turn of a negotiation.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Message {
    /// True when this assistant turn switched the recommended option.
    #[serde(rename = "changedRecommendation")]
    pub changed_recommendation: bool,
    /// Text.
    pub content: String,
    /// When it was written.
    #[serde(rename = "createdAt")]
    pub created_at: DateTime<Utc>,
    /// Message id.
    pub id: String,
    /// Proposal it belongs to.
    #[serde(rename = "proposalId")]
    pub proposal_id: String,
    /// Evidence the reply cites.
    pub references: Vec<Evidence>,
    /// Author role.
    pub role: MessageRole,
}

string_enum! {
    /// Who wrote a negotiation message.
    pub enum MessageRole {
        Unspecified = "unspecified",
        User = "user",
        Assistant = "assistant",
        System = "system",
    }
}

/// Body of `POST /proposals/{id}/messages`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NegotiateRequest {
    /// The user's message.
    pub content: String,
}

/// Response of `POST /proposals/{id}/messages`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NegotiateResponse {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proposal: Option<Proposal>,
    #[serde(rename = "recordedDecision", skip_serializing_if = "Option::is_none")]
    pub recorded_decision: Option<Decision>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply: Option<Message>,
    #[serde(rename = "userMessage", skip_serializing_if = "Option::is_none")]
    pub user_message: Option<Message>,
}

string_enum! {
    /// What a graph node represents.
    pub enum NodeKind {
        Unspecified = "unspecified",
        Repository = "repository",
        Service = "service",
        Library = "library",
        Datastore = "datastore",
        Infrastructure = "infrastructure",
        Pipeline = "pipeline",
        Environment = "environment",
        Deployment = "deployment",
        ContainerImage = "container_image",
        IacModule = "iac_module",
        TestSuite = "test_suite",
        Document = "document",
        ExternalApi = "external_api",
        Owner = "owner",
        Migration = "migration",
    }
}

/// Body of `POST /proposals/{id}/pull-request`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OpenPullRequestRequest {
    /// Option whose artifacts to commit. Empty uses the recommended option.
    #[serde(rename = "optionId", skip_serializing_if = "Option::is_none")]
    pub option_id: Option<String>,
}

string_enum! {
    /// What an operation does.
    pub enum OperationKind {
        Sync = "sync",
        Rollback = "rollback",
        Unknown = "unknown",
    }
}

string_enum! {
    /// Where an operation is, or how it ended. History entries are
    /// `succeeded`, `failed` or `error`.
    pub enum OperationPhase {
        Running = "running",
        Succeeded = "succeeded",
        Failed = "failed",
        Error = "error",
        Terminating = "terminating",
        Unknown = "unknown",
    }
}

/// Response of `POST /applications/{id}/sync` and `/rollback`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OperationStarted {
    /// The started execution that previews, applies and verifies the change; its approval (the `gitops.sync` or `gitops.rollback` policy and a timed `cluster:write` grant) and its outcome are there.
    #[serde(rename = "executionId")]
    pub execution_id: String,
}

/// A reusable, outcome-tracked way of doing something.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pattern {
    /// `deployment`, `ci_cd`, `testing`, `infrastructure`, `security`, `documentation` or `dependency`.
    pub category: String,
    /// `azure`, `aws`, `gcp`, `any`, `self_hosted` or `github`.
    pub cloud: String,
    /// 1 (trivial) – 5 (heavy).
    pub complexity: i64,
    /// Drawbacks.
    pub cons: Vec<String>,
    /// The catalog's cost model: the baseline a proposal rescales per project.
    #[serde(rename = "costLines")]
    pub cost_lines: Vec<CostLine>,
    /// When the pattern was created.
    #[serde(rename = "createdAt")]
    pub created_at: DateTime<Utc>,
    /// Delivery mechanism, e.g. `GitHub Actions + OIDC`.
    pub delivery: String,
    /// Deployments made with it.
    pub deployments: i64,
    /// Estimated monthly cost in USD.
    #[serde(rename = "estimatedMonthlyCostUsd")]
    pub estimated_monthly_cost_usd: f64,
    /// Infrastructure-as-code tool.
    pub iac: String,
    /// Pattern id.
    pub id: String,
    /// Incidents attributed to it.
    pub incidents: i64,
    /// Last time it was used.
    #[serde(rename = "lastUsedAt", skip_serializing_if = "Option::is_none")]
    pub last_used_at: Option<DateTime<Utc>>,
    /// Name.
    pub name: String,
    /// Plan template.
    pub plan: Vec<PlanStep>,
    /// Advantages.
    pub pros: Vec<String>,
    /// Capability keys a project must have, e.g. `dockerfile`.
    pub requires: Vec<String>,
    /// Runtime shape, e.g. `kubernetes`, `serverless_container`.
    pub runtime: String,
    /// Reuse scope.
    pub scope: KnowledgeScope,
    /// 0.0 – 1.0.
    #[serde(rename = "securityScore")]
    pub security_score: f64,
    /// Catalog or learned.
    pub source: PatternSource,
    /// Active or deprecated.
    pub status: PatternStatus,
    /// 0.0 – 1.0.
    #[serde(rename = "successRate")]
    pub success_rate: f64,
    /// Short summary.
    pub summary: String,
    /// Maturity axes a modernization pattern raises (CONTRACT.md §13 keys); empty otherwise.
    #[serde(rename = "targetsAxes")]
    pub targets_axes: Vec<String>,
    /// Technologies involved.
    pub technologies: Vec<String>,
    /// Project names that use this pattern.
    #[serde(rename = "usedBy")]
    pub used_by: Vec<String>,
}

string_enum! {
    /// Where a pattern came from.
    pub enum PatternSource {
        Unspecified = "unspecified",
        Catalog = "catalog",
        Learned = "learned",
    }
}

string_enum! {
    /// Whether a pattern is still offered.
    pub enum PatternStatus {
        Unspecified = "unspecified",
        Active = "active",
        Deprecated = "deprecated",
    }
}

/// One permission an identity holds.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PermissionGrant {
    /// Expiry; null for the identity's base scope.
    #[serde(rename = "expiresAt", skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<DateTime<Utc>>,
    /// Permission, e.g. `database:write`.
    pub permission: String,
}

/// The public face of a user, for naming who did something. Never carries
/// the email address.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Person {
    /// Avatar image URL.
    #[serde(rename = "avatarUrl")]
    pub avatar_url: String,
    /// User id.
    pub id: String,
    /// GitHub login.
    pub login: String,
    /// False for someone who acted in this workspace and has since left it.
    pub member: bool,
    /// Display name, when set on the profile.
    pub name: String,
}

/// A pipeline definition found in the repository.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pipeline {
    /// Pipeline id.
    pub id: String,
    /// Jobs in definition order.
    pub jobs: Vec<PipelineJob>,
    /// Workflow name.
    pub name: String,
    /// Definition path.
    pub path: String,
    /// Project it belongs to.
    #[serde(rename = "projectId")]
    pub project_id: String,
    /// `github_actions`, `gitlab_ci`, ...
    pub provider: String,
    /// Trigger events.
    pub triggers: Vec<String>,
}

/// One job of a pipeline definition.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PipelineJob {
    /// Job key.
    pub key: String,
    /// Job name.
    pub name: String,
    /// Jobs it needs first.
    pub needs: Vec<String>,
    /// Runner label.
    #[serde(rename = "runsOn")]
    pub runs_on: String,
    /// Step names.
    pub steps: Vec<String>,
}

/// One pipeline run observed at the provider.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PipelineRun {
    /// Who triggered it.
    pub actor: String,
    /// Branch.
    pub branch: String,
    /// Commit message.
    #[serde(rename = "commitMessage")]
    pub commit_message: String,
    /// Commit.
    #[serde(rename = "commitSha")]
    pub commit_sha: String,
    /// Duration in seconds.
    #[serde(rename = "durationSeconds")]
    pub duration_seconds: i64,
    /// Trigger event.
    pub event: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failure: Option<RunFailure>,
    /// Provider page URL.
    #[serde(rename = "htmlUrl")]
    pub html_url: String,
    /// Run id.
    pub id: String,
    /// Workflow name.
    #[serde(rename = "pipelineName")]
    pub pipeline_name: String,
    /// Workflow definition path.
    #[serde(rename = "pipelinePath")]
    pub pipeline_path: String,
    /// Project it belongs to.
    #[serde(rename = "projectId")]
    pub project_id: String,
    /// Provider run number.
    #[serde(rename = "runNumber")]
    pub run_number: i64,
    /// When it started.
    #[serde(rename = "startedAt", skip_serializing_if = "Option::is_none")]
    pub started_at: Option<DateTime<Utc>>,
    /// Outcome.
    pub status: RunStatus,
}

/// Response of `GET /projects/{id}/pipeline-runs`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PipelineRunsResponse {
    /// Runs, newest first.
    pub runs: Vec<PipelineRun>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stats: Option<PipelineStats>,
    /// When the runs were last synced from the provider.
    #[serde(rename = "syncedAt", skip_serializing_if = "Option::is_none")]
    pub synced_at: Option<DateTime<Utc>>,
}

/// One stage of a project's pipeline.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PipelineStage {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub candidate: Option<Release>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current: Option<Release>,
    /// The environment.
    pub environment: Environment,
    /// `healthy`, `unhealthy` or `unknown` (no URL configured): a live check, cached for 30 seconds.
    pub health: String,
    #[serde(rename = "lastRun", skip_serializing_if = "Option::is_none")]
    pub last_run: Option<DeploymentRun>,
}

/// Aggregate over the listed pipeline runs.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PipelineStats {
    /// Mean duration in seconds.
    #[serde(rename = "avgDurationSeconds")]
    pub avg_duration_seconds: i64,
    /// Failed runs.
    pub failed: i64,
    /// Succeeded runs.
    pub succeeded: i64,
    /// 0.0 – 1.0 over completed runs.
    #[serde(rename = "successRate")]
    pub success_rate: f64,
    /// Runs counted.
    pub total: i64,
}

/// One unit of work in a plan. Shared by patterns, proposal options and
/// executions so a plan keeps its shape end to end.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlanStep {
    /// Policy key such as `cloud.create_dev_resource`.
    #[serde(rename = "actionType")]
    pub action_type: String,
    /// Tool adapter that would run it: `github`, `docker`, `cloud`, `kubernetes`, `local` or `simulated`.
    pub adapter: String,
    /// Keys of the steps that must succeed first (edges of the execution DAG).
    #[serde(rename = "dependsOn")]
    pub depends_on: Vec<String>,
    /// What the step does, in plain words.
    pub description: String,
    /// Stable key within the plan, referenced by `dependsOn`.
    pub key: String,
    /// Free-form parameters handed to the adapter.
    pub params: BTreeMap<String, String>,
    /// Permissions the executing identity must hold, e.g. `database:write`.
    #[serde(rename = "requiredPermissions")]
    pub required_permissions: Vec<String>,
    /// Short human title of the step.
    pub title: String,
    /// How success is verified after the action, in plain words.
    pub verification: String,
}

/// A change notification from one of the services, as streamed by
/// `GET /events/stream`. The web app invalidates its query caches by
/// `entity` (CONTRACT.md §8, "Live events").
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlatformEvent {
    /// `created`, `updated`, `deleted` or `progress`.
    pub action: String,
    /// When it happened.
    pub at: DateTime<Utc>,
    /// Extra data.
    pub data: BTreeMap<String, String>,
    /// `project`, `scan`, `proposal`, `decision`, `document`, `execution`, `approval`, `pattern`,
    /// for continuous delivery `release`, `deployment` or `environment`, and for code review
    /// and the pull request autopilot `review` (also when a fix or merge execution is
    /// attached to it) or `finding` (also when a fix was drafted for it), and for the GitOps
    /// engine `application` (its sync or health status changed).
    pub entity: String,
    /// Id of the entity that changed.
    #[serde(rename = "entityId")]
    pub entity_id: String,
    /// Project the entity belongs to; null for entities not tied to one.
    #[serde(rename = "projectId", skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    /// Entity status after the change, in the entity's own vocabulary (e.g. `scanning`).
    pub status: String,
}

/// The decision applied to one action type.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Policy {
    /// Stable key, e.g. `deploy.production`.
    #[serde(rename = "actionType")]
    pub action_type: String,
    /// Current decision.
    pub decision: PolicyDecision,
    /// Description.
    pub description: String,
    /// False for defaults that must not be relaxed.
    pub editable: bool,
    /// Label.
    pub label: String,
    /// Risk level.
    pub risk: RiskLevel,
    /// When it last changed.
    #[serde(rename = "updatedAt", skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<DateTime<Utc>>,
}

string_enum! {
    /// What the policy says to do with an action before it runs.
    pub enum PolicyDecision {
        Unspecified = "unspecified",
        Auto = "auto",
        Approval = "approval",
        Required = "required",
        Blocked = "blocked",
    }
}

/// A connected repository.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Project {
    /// When the project was connected.
    #[serde(rename = "createdAt")]
    pub created_at: DateTime<Utc>,
    /// Default branch that is scanned.
    #[serde(rename = "defaultBranch")]
    pub default_branch: String,
    /// Repository description.
    pub description: String,
    /// True when the repository carries a `.sdi.yml`.
    #[serde(rename = "hasConfig")]
    pub has_config: bool,
    /// Project id.
    pub id: String,
    /// True for private repositories.
    #[serde(rename = "isPrivate")]
    pub is_private: bool,
    /// Id of the latest scan, if any.
    #[serde(rename = "lastScanId", skip_serializing_if = "Option::is_none")]
    pub last_scan_id: Option<String>,
    /// When the latest scan finished.
    #[serde(rename = "lastScannedAt", skip_serializing_if = "Option::is_none")]
    pub last_scanned_at: Option<DateTime<Utc>>,
    /// Delivery maturity 0–100 (CONTRACT.md §13). 0 until the first scan succeeds.
    #[serde(rename = "maturityScore")]
    pub maturity_score: i64,
    /// Observe or execute mode.
    pub mode: ProjectMode,
    /// Display name (the repository name).
    pub name: String,
    /// Number of unanswered questions.
    #[serde(rename = "openQuestions")]
    pub open_questions: i64,
    /// Primary language reported by GitHub.
    #[serde(rename = "primaryLanguage")]
    pub primary_language: String,
    /// `owner/name` on GitHub.
    #[serde(rename = "repoFullName")]
    pub repo_full_name: String,
    /// Repository page URL.
    #[serde(rename = "repoUrl")]
    pub repo_url: String,
    /// Top technologies, for list display.
    pub stack: Vec<String>,
    /// Scan lifecycle status.
    pub status: ProjectStatus,
    /// One-line understanding. Empty until the first scan succeeds.
    pub tldr: String,
}

/// What the repository declared in `.sdi.yml` (CONTRACT.md §12). Values that
/// the file does not set are null, so the UI can tell "not configured" from
/// a configured empty value.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectConfig {
    /// Monthly budget in USD; becomes the budget constraint on every proposal.
    #[serde(rename = "budgetMonthlyUsd", skip_serializing_if = "Option::is_none")]
    pub budget_monthly_usd: Option<f64>,
    /// `vm`, `azure`, `aws`, `gcp`, `kubernetes`, `fly`, `render` or `none`.
    #[serde(rename = "deployTarget", skip_serializing_if = "Option::is_none")]
    pub deploy_target: Option<String>,
    /// Declared environments, e.g. `staging`, `production`.
    pub environments: Vec<String>,
    /// Parse problems, in plain words. The config is ignored when non-empty.
    pub errors: Vec<String>,
    /// Health path polled by `container.run`.
    #[serde(rename = "healthPath", skip_serializing_if = "Option::is_none")]
    pub health_path: Option<String>,
    /// Repository path of the file, when present.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Port the service listens on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<i64>,
    /// True when the repository carries the file.
    pub present: bool,
    /// Cloud region.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    /// Globs excluded from the scan.
    #[serde(rename = "scanExclude")]
    pub scan_exclude: Vec<String>,
    /// Test command used by the docker adapter's `tests.run_local`.
    #[serde(rename = "testCommand", skip_serializing_if = "Option::is_none")]
    pub test_command: Option<String>,
}

string_enum! {
    /// Observe is read-only analysis (the default); execute allows policy-gated actions.
    pub enum ProjectMode {
        Unspecified = "unspecified",
        Observe = "observe",
        Execute = "execute",
    }
}

string_enum! {
    /// Lifecycle of a connected project.
    pub enum ProjectStatus {
        Unspecified = "unspecified",
        Pending = "pending",
        Scanning = "scanning",
        Ready = "ready",
        Failed = "failed",
    }
}

/// Body of `POST /environments/{id}/promote` (approver).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PromoteRequest {
    /// Release to deploy; null promotes the stage's candidate.
    #[serde(rename = "releaseId", skip_serializing_if = "Option::is_none")]
    pub release_id: Option<String>,
}

/// A ranked, evidence-backed set of options for one project.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Proposal {
    /// Option that was accepted, if any.
    #[serde(rename = "acceptedOptionId", skip_serializing_if = "Option::is_none")]
    pub accepted_option_id: Option<String>,
    /// Constraints agreed so far.
    pub constraints: Vec<Constraint>,
    /// When the proposal was created.
    #[serde(rename = "createdAt")]
    pub created_at: DateTime<Utc>,
    /// Execution created from the accepted option, if any.
    #[serde(rename = "executionId", skip_serializing_if = "Option::is_none")]
    pub execution_id: Option<String>,
    /// Proposal id.
    pub id: String,
    /// Kind.
    pub kind: ProposalKind,
    /// Options, best rank first.
    pub options: Vec<ProposalOption>,
    /// Project it belongs to.
    #[serde(rename = "projectId")]
    pub project_id: String,
    /// What the user asked for, if anything.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    /// `heuristic` or `claude`.
    pub reasoner: String,
    /// Currently recommended option.
    #[serde(rename = "recommendedOptionId")]
    pub recommended_option_id: String,
    /// Bumped every time negotiation re-ranks the options.
    pub revision: i64,
    /// Status.
    pub status: ProposalStatus,
    /// Summary.
    pub summary: String,
    /// Title.
    pub title: String,
    /// When it last changed.
    #[serde(rename = "updatedAt")]
    pub updated_at: DateTime<Utc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weights: Option<ScoreWeights>,
}

string_enum! {
    /// What a proposal is about. `modernization` moves a legacy or transitional
    /// project up the maturity axes (CONTRACT.md §6).
    pub enum ProposalKind {
        Unspecified = "unspecified",
        Deployment = "deployment",
        Infrastructure = "infrastructure",
        CiCd = "ci_cd",
        Testing = "testing",
        Security = "security",
        Documentation = "documentation",
        Dependency = "dependency",
        Modernization = "modernization",
    }
}

/// One ranked option of a proposal. The generated files are not inlined
/// (they can be large); `artifactCount` says how many
/// `GET /proposals/{id}/options/{optionId}/artifacts` returns.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProposalOption {
    /// Number of generated files; fetch them from the artifacts route.
    #[serde(rename = "artifactCount")]
    pub artifact_count: i64,
    /// Drawbacks.
    pub cons: Vec<String>,
    /// Cost model behind `estimatedMonthlyCostUsd`.
    #[serde(rename = "costBreakdown")]
    pub cost_breakdown: Vec<CostLine>,
    /// Estimated monthly cost in USD.
    #[serde(rename = "estimatedMonthlyCostUsd")]
    pub estimated_monthly_cost_usd: f64,
    /// Evidence behind the ranking.
    pub evidence: Vec<Evidence>,
    /// Option id.
    pub id: String,
    /// Pattern the option is built from.
    #[serde(rename = "patternId")]
    pub pattern_id: String,
    /// Plan that would be executed.
    pub plan: Vec<PlanStep>,
    /// Advantages.
    pub pros: Vec<String>,
    /// 1 is the best ranked option.
    pub rank: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub score: Option<ScoreBreakdown>,
    /// Summary.
    pub summary: String,
    /// Title.
    pub title: String,
    /// Pattern requirements this project does not meet yet.
    #[serde(rename = "unmetRequirements")]
    pub unmet_requirements: Vec<String>,
}

string_enum! {
    /// Lifecycle of a proposal.
    pub enum ProposalStatus {
        Unspecified = "unspecified",
        Proposed = "proposed",
        Negotiating = "negotiating",
        Accepted = "accepted",
        Rejected = "rejected",
        Superseded = "superseded",
    }
}

/// Body of `POST /reviews/{id}/publish`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PublishReviewRequest {
    /// `comment` (default), `request_changes` or `approve`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event: Option<String>,
}

/// One pull request with its files, diff and knowledge links.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PullRequest {
    /// Description (Markdown) as written on GitHub.
    pub body: String,
    /// Changed files, at most 200.
    pub files: Vec<ChangedFile>,
    /// Graph node ids the change reaches (impact walk from every changed path, at most 60).
    #[serde(rename = "impactedNodeIds")]
    pub impacted_node_ids: Vec<String>,
    /// The summary.
    pub summary: PullRequestSummary,
    /// Facts whose evidence lives in a changed file.
    #[serde(rename = "touchedFactIds")]
    pub touched_fact_ids: Vec<String>,
}

/// A pull request as GitHub lists it, with the id of its latest SDI review.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PullRequestSummary {
    /// Lines added.
    pub additions: i64,
    /// Author login.
    pub author: String,
    /// Author avatar.
    #[serde(rename = "authorAvatarUrl")]
    pub author_avatar_url: String,
    /// Target branch.
    #[serde(rename = "baseRef")]
    pub base_ref: String,
    /// Files changed, as GitHub counts them.
    #[serde(rename = "changedFiles")]
    pub changed_files: i64,
    /// When it was opened.
    #[serde(rename = "createdAt", skip_serializing_if = "Option::is_none")]
    pub created_at: Option<DateTime<Utc>>,
    /// Lines removed.
    pub deletions: i64,
    /// Source branch.
    #[serde(rename = "headRef")]
    pub head_ref: String,
    /// `owner/name` of the repository the head branch lives in; differs from the project's repository for a pull request from a fork.
    #[serde(rename = "headRepo")]
    pub head_repo: String,
    /// Head commit; a review is identified by it.
    #[serde(rename = "headSha")]
    pub head_sha: String,
    /// Link to the pull request on GitHub.
    #[serde(rename = "htmlUrl")]
    pub html_url: String,
    /// The author is a bot account.
    #[serde(rename = "isBot")]
    pub is_bot: bool,
    /// The author is Dependabot.
    #[serde(rename = "isDependabot")]
    pub is_dependabot: bool,
    /// The head branch lives in another repository: SDI cannot commit fixes to it (CONTRACT.md §23).
    #[serde(rename = "isFork")]
    pub is_fork: bool,
    /// The latest SDI review of this pull request, if any.
    #[serde(rename = "latestReviewId", skip_serializing_if = "Option::is_none")]
    pub latest_review_id: Option<String>,
    /// GitHub number.
    pub number: i64,
    /// Project the pull request belongs to.
    #[serde(rename = "projectId")]
    pub project_id: String,
    /// `open` | `closed` | `merged` | `draft`.
    pub state: String,
    /// Title.
    pub title: String,
    /// When it last changed.
    #[serde(rename = "updatedAt", skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<DateTime<Utc>>,
}

/// Response of `GET /projects/{id}/pull-requests`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PullRequestsResponse {
    /// The pull requests.
    #[serde(rename = "pullRequests")]
    pub pull_requests: Vec<PullRequestSummary>,
    /// When the list was last synced from GitHub; null before the first sync.
    #[serde(rename = "syncedAt", skip_serializing_if = "Option::is_none")]
    pub synced_at: Option<DateTime<Utc>>,
}

/// Response of `POST /workspaces/{id}/data/purge-code-cache`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PurgeResult {
    /// Cached file contents removed.
    #[serde(rename = "filesDeleted")]
    pub files_deleted: i64,
    /// Cached repository trees removed.
    #[serde(rename = "treesDeleted")]
    pub trees_deleted: i64,
}

/// Something the scan could not know. Asked once, remembered afterwards.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Question {
    /// True when a free-text answer is accepted.
    #[serde(rename = "allowFreeText")]
    pub allow_free_text: bool,
    /// The answer, once given.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answer: Option<String>,
    /// When it was answered.
    #[serde(rename = "answeredAt", skip_serializing_if = "Option::is_none")]
    pub answered_at: Option<DateTime<Utc>>,
    /// `user` or `config` (answered by `.sdi.yml`). Null while open.
    #[serde(rename = "answeredBy", skip_serializing_if = "Option::is_none")]
    pub answered_by: Option<String>,
    /// Question id.
    pub id: String,
    /// Stable machine key, e.g. `deployment_target`.
    pub key: String,
    /// Suggested answers.
    pub options: Vec<String>,
    /// Project the question belongs to.
    #[serde(rename = "projectId")]
    pub project_id: String,
    /// The question shown to the user.
    pub prompt: String,
    /// Why the platform could not detect it on its own.
    pub reason: String,
}

/// What one tiny call to the workspace's model reported, or which setting
/// keeps the model from being called (CONTRACT.md §19).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReasonerTest {
    /// Scheme and host the call goes to, never a path or a query.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,
    /// Tokens the call spent; 0 when no call was made.
    #[serde(rename = "inputTokens")]
    pub input_tokens: i64,
    /// How long the provider took; 0 when no call was made.
    #[serde(rename = "latencyMs")]
    pub latency_ms: i64,
    /// A sentence: what works, or what to change and where.
    pub message: String,
    /// The model the call uses; null when none is named.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Tokens the reply spent; 0 when no call was made.
    #[serde(rename = "outputTokens")]
    pub output_tokens: i64,
    /// `anthropic` or `openai_compatible`.
    pub provider: String,
    /// `ok`, `off` (the data controls keep the reasoner off), `heuristic`
    /// (the settings choose the built-in reasoner), `no_key`, `no_model`,
    /// `cap_reached`, `provider_error` or `identity_unavailable`.
    pub status: String,
}

/// Body of `POST /auth/desktop/token`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RedeemDesktopCodeRequest {
    /// The one-time code from the redirect.
    pub code: String,
    /// What the challenge was made from.
    pub verifier: String,
}

/// Body of `POST /applications/{id}/refresh` (member). It may be left out.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RefreshApplicationRequest {
    /// Render again instead of using the cached manifests of the same commit (Argo CD's hard refresh). Default false.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hard: Option<bool>,
}

/// Where images live. One per workspace is the default; GHCR needs no secret.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Registry {
    /// `github_token` (GHCR), `oidc` (cloud registries, reachable from CI only) or `secret`.
    pub auth: String,
    /// When it was created.
    #[serde(rename = "createdAt")]
    pub created_at: DateTime<Utc>,
    /// e.g. `ghcr.io`, `myorg.azurecr.io`.
    pub host: String,
    /// Registry id.
    pub id: String,
    /// True for the registry releases use when their environment names none.
    #[serde(rename = "isDefault")]
    pub is_default: bool,
    /// `ghcr`, `dockerhub`, `acr`, `ecr`, `gar` or `generic`.
    pub kind: String,
    /// Name shown in the workspace.
    pub name: String,
    /// Org, user or project path images are pushed under.
    pub namespace: String,
    /// Name of the workspace secret holding the password or token; null unless `auth` is `secret`.
    #[serde(rename = "passwordSecret", skip_serializing_if = "Option::is_none")]
    pub password_secret: Option<String>,
    /// When it last changed.
    #[serde(rename = "updatedAt")]
    pub updated_at: DateTime<Utc>,
    /// Name of the workspace secret holding the user name (never the value); null unless `auth` is `secret`.
    #[serde(rename = "usernameSecret", skip_serializing_if = "Option::is_none")]
    pub username_secret: Option<String>,
}

/// Body of `POST /proposals/{id}/reject`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RejectProposalRequest {
    /// Why it was rejected.
    pub reason: String,
}

string_enum! {
    /// Family of a graph relation.
    pub enum RelationCategory {
        Unspecified = "unspecified",
        Ownership = "ownership",
        Structure = "structure",
        Source = "source",
        Execution = "execution",
        Infrastructure = "infrastructure",
        Validation = "validation",
        Governance = "governance",
        Outcome = "outcome",
    }
}

/// One immutable image at one commit.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Release {
    /// Commit the image was built from.
    #[serde(rename = "commitSha")]
    pub commit_sha: String,
    /// When it was created.
    #[serde(rename = "createdAt")]
    pub created_at: DateTime<Utc>,
    /// Who created it (`system` for webhooks).
    #[serde(rename = "createdBy", skip_serializing_if = "Option::is_none")]
    pub created_by: Option<String>,
    /// Names of the environments this release currently runs in, in promotion order.
    #[serde(rename = "deployedTo")]
    pub deployed_to: Vec<String>,
    /// `sha256:…` once known; null before the registry or the build reported it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub digest: Option<String>,
    /// Release id.
    pub id: String,
    /// `host/namespace/name`, without tag.
    pub image: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inspection: Option<ReleaseInspection>,
    /// Commit subjects since the previous release, Markdown.
    pub notes: String,
    /// The CI run that built it, when a webhook created the release.
    #[serde(rename = "pipelineRunId", skip_serializing_if = "Option::is_none")]
    pub pipeline_run_id: Option<String>,
    /// Project it belongs to.
    #[serde(rename = "projectId")]
    pub project_id: String,
    /// `pipeline`, `package` or `manual`.
    pub source: String,
    /// Image tag.
    pub tag: String,
    /// The registry confirmed the manifest exists.
    pub verified: bool,
    /// Tag shown to people, e.g. `v1.4.2` or the short SHA.
    pub version: String,
}

/// What reverse-engineering the release image found (CONTRACT.md §22.1).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReleaseInspection {
    /// Findings in the report.
    #[serde(rename = "findingCount")]
    pub finding_count: i64,
    /// When the report was made.
    #[serde(rename = "inspectedAt")]
    pub inspected_at: DateTime<Utc>,
    /// Most severe finding: `info`, `low`, `medium`, `high` or `critical`; null without findings.
    #[serde(rename = "maxSeverity", skip_serializing_if = "Option::is_none")]
    pub max_severity: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub report: Option<InspectionReport>,
    /// `passed`, `findings` or `incomplete`.
    pub status: String,
}

/// A way out of a failure.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RemediationOption {
    /// Description.
    pub description: String,
    /// What choosing it changes in the plan.
    pub effect: String,
    /// Option id, passed to `POST /executions/{id}/resolve`.
    pub id: String,
    /// Short label.
    pub label: String,
    /// True for the suggested option.
    pub recommended: bool,
}

/// One file's text at the scanned commit.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RepoFile {
    /// The file is not text (NUL bytes or a known binary extension).
    pub binary: bool,
    /// Commit the content belongs to.
    #[serde(rename = "commitSha")]
    pub commit_sha: String,
    /// UTF-8 text; empty when binary.
    pub content: String,
    /// Ids of the facts detected from this file.
    #[serde(rename = "factIds")]
    pub fact_ids: Vec<String>,
    /// `https://github.com/{owner}/{repo}/blob/{sha}/{path}`.
    #[serde(rename = "htmlUrl")]
    pub html_url: String,
    /// Lowercase language id from the extension; empty when unknown.
    pub language: String,
    /// Repository-relative path.
    pub path: String,
    /// Size in bytes on GitHub.
    pub size: i64,
    /// Content was cut at the 1 MiB limit; `size` is the real size.
    pub truncated: bool,
}

/// Every entry of the repository at the scanned commit, sorted by path.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RepoTree {
    /// Commit the last successful scan analysed.
    #[serde(rename = "commitSha")]
    pub commit_sha: String,
    /// Files and directories, sorted by path.
    pub entries: Vec<RepoTreeEntry>,
    /// Project id.
    #[serde(rename = "projectId")]
    pub project_id: String,
    /// GitHub truncated the recursive tree (very large repositories).
    pub truncated: bool,
}

/// One file or directory of the repository tree.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RepoTreeEntry {
    /// True for directories.
    #[serde(rename = "isDir")]
    pub is_dir: bool,
    /// Lowercase language id from the extension, e.g. `typescript`; empty when unknown.
    pub language: String,
    /// Last path component.
    pub name: String,
    /// Repository-relative path, e.g. `web/src/App.tsx`.
    pub path: String,
    /// Size in bytes; 0 for directories.
    pub size: i64,
}

/// Body of `POST /executions/{id}/resolve`. One of `optionId` or `instruction` is required.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ResolveFailureRequest {
    /// Free-text instruction instead of an option.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instruction: Option<String>,
    /// One of the failure's remediation option ids.
    #[serde(rename = "optionId", skip_serializing_if = "Option::is_none")]
    pub option_id: Option<String>,
}

/// How one resource differs between the cluster and the desired state.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ResourceDiff {
    /// Unified diff from live to desired; null when they match.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diff: Option<String>,
    /// API group; `""` is the core group.
    pub group: String,
    /// Kind.
    pub kind: String,
    /// The live object, normalised YAML with `Secret` values masked; null when it is not in the cluster.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub live: Option<String>,
    /// Name.
    pub name: String,
    /// Namespace; null for cluster-scoped resources.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub namespace: Option<String>,
    /// `synced`, `out_of_sync`, `missing` or `extraneous`.
    #[serde(rename = "syncStatus")]
    pub sync_status: SyncStatus,
    /// The desired object, normalised YAML with `Secret` values masked; null when it is no longer desired.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
}

/// One resource the application manages, live or desired.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ResourceStatus {
    /// API group; `""` is the core group, as Kubernetes writes it.
    pub group: String,
    /// Why it has that health, as the check said it; null when it said nothing.
    #[serde(rename = "healthMessage", skip_serializing_if = "Option::is_none")]
    pub health_message: Option<String>,
    #[serde(rename = "healthStatus", skip_serializing_if = "Option::is_none")]
    pub health_status: Option<HealthStatus>,
    /// A sync hook (`argocd.argoproj.io/hook`), not part of the steady state.
    pub hook: bool,
    /// Kind, e.g. `Deployment`.
    pub kind: String,
    /// Name.
    pub name: String,
    /// Namespace; null for cluster-scoped resources.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub namespace: Option<String>,
    /// `synced`, `out_of_sync`, `missing` or `extraneous`.
    #[serde(rename = "syncStatus")]
    pub sync_status: SyncStatus,
    /// `argocd.argoproj.io/sync-wave`.
    #[serde(rename = "syncWave")]
    pub sync_wave: i64,
    /// API version.
    pub version: String,
}

/// A review of one pull request at one head commit.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Review {
    /// When it was started.
    #[serde(rename = "createdAt")]
    pub created_at: DateTime<Utc>,
    /// Why it failed, when it did.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Files the review read.
    #[serde(rename = "filesReviewed")]
    pub files_reviewed: i64,
    /// Findings. Empty in list responses.
    pub findings: Vec<Finding>,
    /// Findings accepted so far.
    #[serde(rename = "findingsAccepted")]
    pub findings_accepted: i64,
    /// Findings nobody accepted or dismissed yet; also in list responses.
    #[serde(rename = "findingsOpen")]
    pub findings_open: i64,
    /// Findings proposed.
    #[serde(rename = "findingsTotal")]
    pub findings_total: i64,
    /// Latest execution that commits this review's fixes (CONTRACT.md §23); null when none was requested.
    #[serde(rename = "fixExecutionId", skip_serializing_if = "Option::is_none")]
    pub fix_execution_id: Option<String>,
    /// Accepted findings with a replacement (`suggestionSource` `rule` or `model`) that no fix execution carries yet: what `POST /reviews/{id}/apply-fixes` would commit. Examples never count.
    #[serde(rename = "fixesReady")]
    pub fixes_ready: i64,
    /// Head commit reviewed.
    #[serde(rename = "headSha")]
    pub head_sha: String,
    /// Review id.
    pub id: String,
    /// Latest execution that merges this pull request; null when none was requested.
    #[serde(rename = "mergeExecutionId", skip_serializing_if = "Option::is_none")]
    pub merge_execution_id: Option<String>,
    /// Pull request author.
    #[serde(rename = "prAuthor")]
    pub pr_author: String,
    /// Pull request number.
    #[serde(rename = "prNumber")]
    pub pr_number: i64,
    /// Pull request title.
    #[serde(rename = "prTitle")]
    pub pr_title: String,
    /// Project.
    #[serde(rename = "projectId")]
    pub project_id: String,
    /// Project display name.
    #[serde(rename = "projectName")]
    pub project_name: String,
    /// GitHub review URL once published.
    #[serde(rename = "publishedUrl", skip_serializing_if = "Option::is_none")]
    pub published_url: Option<String>,
    /// `heuristic` | `claude`.
    pub reasoner: String,
    /// Who started it (`system` for webhooks).
    #[serde(rename = "requestedBy")]
    pub requested_by: String,
    /// Where the review is.
    pub status: ReviewStatus,
    /// The rail.
    pub steps: Vec<ReviewStep>,
    /// Markdown walkthrough. `null` in list responses.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    /// When it last changed.
    #[serde(rename = "updatedAt")]
    pub updated_at: DateTime<Utc>,
}

/// One entry of the review activity log.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewActivity {
    /// `review.started` | `review.proposed` | `finding.accepted` | `finding.dismissed` | `review.published` | `review.failed` | `fix.drafted` | `fixes.requested` | `merge.requested`.
    pub action: String,
    /// Who did it (`system` for the pipeline).
    pub actor: String,
    /// When.
    pub at: DateTime<Utc>,
    /// What happened, in a line.
    pub detail: String,
    /// Entry id.
    pub id: String,
    /// Pull request number.
    #[serde(rename = "prNumber")]
    pub pr_number: i64,
    /// Project.
    #[serde(rename = "projectId")]
    pub project_id: String,
    /// Project display name.
    #[serde(rename = "projectName")]
    pub project_name: String,
    /// Review.
    #[serde(rename = "reviewId")]
    pub review_id: String,
}

string_enum! {
    /// Where a review is in its pipeline.
    pub enum ReviewStatus {
        Unspecified = "unspecified",
        Context = "context",
        Analyzing = "analyzing",
        Proposed = "proposed",
        Published = "published",
        Failed = "failed",
    }
}

/// One step of the review rail.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewStep {
    /// What the step found or why it failed.
    pub detail: String,
    /// Wall time of the step.
    #[serde(rename = "durationMs")]
    pub duration_ms: i64,
    /// `context` | `analyze` | `findings` | `summary` | `publish`.
    pub key: String,
    /// Label.
    pub label: String,
    /// `pending` | `running` | `done` | `failed`.
    pub status: String,
}

string_enum! {
    /// How much damage an action can do. Drives the approval policy.
    pub enum RiskLevel {
        Unspecified = "unspecified",
        Safe = "safe",
        Medium = "medium",
        High = "high",
        Blocked = "blocked",
    }
}

string_enum! {
    /// Ordered: each role includes the ones below it (CONTRACT.md §18).
    pub enum Role {
        Unspecified = "unspecified",
        Viewer = "viewer",
        Member = "member",
        Approver = "approver",
        Admin = "admin",
        Owner = "owner",
    }
}

/// Body of `POST /applications/{id}/rollback` (approver).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RollbackApplicationRequest {
    /// The history entry whose source is synced again (`GET /applications/{id}/history`).
    #[serde(rename = "historyId")]
    pub history_id: String,
    /// Also delete resources the earlier state did not have. Default false.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prune: Option<bool>,
}

/// Body of `POST /environments/{id}/rollback` (approver).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RollbackRequest {
    /// Why, for the audit trail.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// Release to go back to; null picks the previous successful one.
    #[serde(rename = "releaseId", skip_serializing_if = "Option::is_none")]
    pub release_id: Option<String>,
}

/// Root cause of a failed run.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RunFailure {
    /// Failed job.
    pub job: String,
    /// Failed step.
    pub step: String,
    /// What to try.
    #[serde(rename = "suggestedFix")]
    pub suggested_fix: String,
    /// What went wrong.
    pub summary: String,
}

string_enum! {
    /// Outcome of a pipeline run.
    pub enum RunStatus {
        Unspecified = "unspecified",
        Queued = "queued",
        InProgress = "in_progress",
        Succeeded = "succeeded",
        Failed = "failed",
        Cancelled = "cancelled",
        Skipped = "skipped",
    }
}

/// One analysis run over a project's default branch.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Scan {
    /// Commit that was analysed.
    #[serde(rename = "commitSha")]
    pub commit_sha: String,
    /// Graph edges produced.
    #[serde(rename = "edgesFound")]
    pub edges_found: i64,
    /// Error text for failed scans.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Facts produced.
    #[serde(rename = "factsFound")]
    pub facts_found: i64,
    /// Files whose content was analysed.
    #[serde(rename = "filesAnalyzed")]
    pub files_analyzed: i64,
    /// Files in the tree.
    #[serde(rename = "filesTotal")]
    pub files_total: i64,
    /// When the scan finished.
    #[serde(rename = "finishedAt", skip_serializing_if = "Option::is_none")]
    pub finished_at: Option<DateTime<Utc>>,
    /// Scan id.
    pub id: String,
    /// Graph nodes produced.
    #[serde(rename = "nodesFound")]
    pub nodes_found: i64,
    /// Project the scan belongs to.
    #[serde(rename = "projectId")]
    pub project_id: String,
    /// Stages in order.
    pub stages: Vec<ScanStage>,
    /// When the scan started.
    #[serde(rename = "startedAt", skip_serializing_if = "Option::is_none")]
    pub started_at: Option<DateTime<Utc>>,
    /// Scan status.
    pub status: ScanStatus,
}

/// One stage of a scan, for progress display.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScanStage {
    /// Progress detail or error text.
    pub detail: String,
    /// Stable key, e.g. `fetch_tree`.
    pub key: String,
    /// Human label.
    pub label: String,
    /// Stage status.
    pub status: StageStatus,
}

string_enum! {
    /// Lifecycle of a scan.
    pub enum ScanStatus {
        Unspecified = "unspecified",
        Queued = "queued",
        Running = "running",
        Succeeded = "succeeded",
        Failed = "failed",
    }
}

/// Ranking signals, each 0.0 – 1.0; `overall` is the weighted sum.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScoreBreakdown {
    /// Share of pattern requirements the project meets.
    #[serde(rename = "architectureFit")]
    pub architecture_fit: f64,
    /// Cheaper is higher.
    pub cost: f64,
    /// Weighted sum.
    pub overall: f64,
    /// Agreement with active decisions.
    pub policy: f64,
    /// Decay since the pattern was last used.
    pub recency: f64,
    /// Pattern security score.
    pub security: f64,
    /// Cosine similarity between project profile and pattern.
    #[serde(rename = "semanticSimilarity")]
    pub semantic_similarity: f64,
    /// Pattern success rate.
    pub success: f64,
}

/// Relative weight of each signal. Negotiation changes these.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScoreWeights {
    /// Weight of architecture fit.
    #[serde(rename = "architectureFit")]
    pub architecture_fit: f64,
    /// Weight of cost.
    pub cost: f64,
    /// Weight of policy agreement.
    pub policy: f64,
    /// Weight of recency.
    pub recency: f64,
    /// Weight of security.
    pub security: f64,
    /// Weight of semantic similarity.
    #[serde(rename = "semanticSimilarity")]
    pub semantic_similarity: f64,
    /// Weight of success rate.
    pub success: f64,
}

/// A workspace secret as the API shows it: the value never leaves the
/// identity service.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SecretInfo {
    /// What it is for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Last 4 characters of the value, for recognition only; null for short values.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    /// Upper snake case, e.g. `JENKINS_TOKEN`.
    pub name: String,
    /// When it was stored last.
    #[serde(rename = "updatedAt")]
    pub updated_at: DateTime<Utc>,
    /// Login of whoever stored it last.
    #[serde(rename = "updatedBy", skip_serializing_if = "Option::is_none")]
    pub updated_by: Option<String>,
}

/// A project's vulnerable dependencies and the state of Dependabot on its
/// repository. Computed per request (cached 5 minutes); nothing is stored.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SecurityOverview {
    /// Dependabot alerts: `enabled` | `disabled` | `unknown` (the token may not read the setting).
    pub alerts: String,
    /// Counts per severity, most severe first.
    #[serde(rename = "bySeverity")]
    pub by_severity: Vec<SeverityCount>,
    /// When GitHub was read.
    #[serde(rename = "checkedAt")]
    pub checked_at: DateTime<Utc>,
    /// Ecosystems the configuration names.
    #[serde(rename = "configEcosystems")]
    pub config_ecosystems: Vec<String>,
    /// Its path (`.github/dependabot.yml`); null when there is none.
    #[serde(rename = "configPath", skip_serializing_if = "Option::is_none")]
    pub config_path: Option<String>,
    /// A Dependabot configuration file exists on the default branch.
    #[serde(rename = "configPresent")]
    pub config_present: bool,
    /// An open execution that turns Dependabot on for this project; null when none is running.
    #[serde(rename = "configureExecutionId", skip_serializing_if = "Option::is_none")]
    pub configure_execution_id: Option<String>,
    /// Open pull requests by Dependabot.
    #[serde(rename = "openDependabotPullRequests")]
    pub open_dependabot_pull_requests: i64,
    /// Project.
    #[serde(rename = "projectId")]
    pub project_id: String,
    /// Dependabot security updates: `enabled` | `paused` | `disabled` | `unknown`.
    #[serde(rename = "securityUpdates")]
    pub security_updates: String,
    /// Where the list came from: `dependabot` (GitHub's open alerts), `osv` (the manifest versions looked up at OSV) or `none` (neither answered).
    pub source: String,
    /// Why it is not Dependabot's list, as a sentence; null when it is.
    #[serde(rename = "sourceNote", skip_serializing_if = "Option::is_none")]
    pub source_note: Option<String>,
    /// More exist than were read.
    pub truncated: bool,
    /// The vulnerabilities, most severe first.
    pub vulnerabilities: Vec<Vulnerability>,
}

/// Health of one backing service.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ServiceHealth {
    /// Error text when the check failed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// Round trip of the health check in milliseconds.
    #[serde(rename = "latencyMs")]
    pub latency_ms: i64,
    /// `knowledge`, `intelligence` or `execution`.
    pub name: String,
    /// Health status.
    pub status: ServiceStatus,
    /// gRPC endpoint the gateway talks to.
    pub url: String,
}

string_enum! {
    /// Result of one gRPC health check.
    pub enum ServiceStatus {
        Serving = "serving",
        NotServing = "not_serving",
        Unreachable = "unreachable",
    }
}

/// Body of `PATCH /projects/{id}/mode`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SetProjectModeRequest {
    /// Mode to switch to.
    pub mode: ProjectMode,
}

/// Body of `PUT /workspaces/{id}/data-controls/reasoner-key`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SetReasonerKeyRequest {
    /// The workspace's own model API key; empty removes it. Never returned.
    #[serde(rename = "apiKey")]
    pub api_key: String,
}

/// Body of `PUT /workspaces/{id}/secrets/{name}` (admin). The value is
/// write-only.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SetSecretRequest {
    /// What it is for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The secret value; stored encrypted, never returned.
    pub value: String,
}

/// Response of `GET /settings` and `PATCH /settings`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Ranking defaults and the reasoner (intelligence service).
    pub intelligence: IntelligenceSettings,
    /// Scanner limits (knowledge service).
    pub knowledge: KnowledgeSettings,
}

/// How many vulnerabilities have one severity.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SeverityCount {
    /// Vulnerabilities of that severity.
    pub count: i64,
    /// `critical` | `high` | `medium` | `low` | `unknown`.
    pub severity: String,
}

/// A project that looks like the requested one.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SimilarProject {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project: Option<Project>,
    /// Technologies both projects use.
    #[serde(rename = "sharedTechnologies")]
    pub shared_technologies: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub similarity: Option<SimilarityBreakdown>,
}

/// Per-dimension similarity between two projects.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SimilarityBreakdown {
    /// Architecture similarity.
    pub architecture: f64,
    /// Cloud similarity.
    pub cloud: f64,
    /// Database similarity.
    pub database: f64,
    /// Deployment similarity.
    pub deployment: f64,
    /// Infrastructure-as-code similarity.
    pub iac: f64,
    /// Weighted overall.
    pub overall: f64,
}

string_enum! {
    /// How the source is rendered. Null (not said) detects it:
    /// `kustomization.yaml` means kustomize, `Chart.yaml` helm, else a directory.
    /// A request body naming any other type is a 400 here.
    pub enum SourceType {
        Directory = "directory",
        Kustomize = "kustomize",
        Helm = "helm",
    }
}

string_enum! {
    /// Lifecycle of one scan stage.
    pub enum StageStatus {
        Unspecified = "unspecified",
        Pending = "pending",
        Running = "running",
        Done = "done",
        Failed = "failed",
        Skipped = "skipped",
    }
}

/// Body of `POST /executions/{id}/start`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StartExecutionRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fault: Option<FaultInjection>,
}

/// One step of an execution.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Step {
    /// Policy key, e.g. `deploy.staging`.
    #[serde(rename = "actionType")]
    pub action_type: String,
    /// Adapter that runs it.
    pub adapter: String,
    /// Approval gating this step, if any.
    #[serde(rename = "approvalId", skip_serializing_if = "Option::is_none")]
    pub approval_id: Option<String>,
    /// Attempts so far.
    pub attempts: i64,
    /// True once the result was verified and checkpointed.
    pub checkpointed: bool,
    /// Keys of the steps it depends on.
    #[serde(rename = "dependsOn")]
    pub depends_on: Vec<String>,
    /// Description.
    pub description: String,
    /// When the last attempt finished.
    #[serde(rename = "finishedAt", skip_serializing_if = "Option::is_none")]
    pub finished_at: Option<DateTime<Utc>>,
    /// Step id.
    pub id: String,
    /// Stable key within the plan.
    pub key: String,
    /// Tool output of the last attempt.
    pub output: String,
    /// Adapter parameters.
    pub params: BTreeMap<String, String>,
    /// Policy decision applied.
    #[serde(rename = "policyDecision")]
    pub policy_decision: PolicyDecision,
    /// Position in the plan.
    pub position: i64,
    /// Permissions the identity must hold.
    #[serde(rename = "requiredPermissions")]
    pub required_permissions: Vec<String>,
    /// Risk of the action.
    pub risk: RiskLevel,
    /// When the last attempt started.
    #[serde(rename = "startedAt", skip_serializing_if = "Option::is_none")]
    pub started_at: Option<DateTime<Utc>>,
    /// Status.
    pub status: StepStatus,
    /// Title.
    pub title: String,
    /// How success is verified.
    pub verification: String,
}

string_enum! {
    /// State of one step.
    pub enum StepStatus {
        Unspecified = "unspecified",
        Pending = "pending",
        WaitingApproval = "waiting_approval",
        Ready = "ready",
        Running = "running",
        Verifying = "verifying",
        Succeeded = "succeeded",
        Failed = "failed",
        Blocked = "blocked",
        Skipped = "skipped",
        Cancelled = "cancelled",
    }
}

/// Body of `POST /decisions/{id}/supersede`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SupersedeDecisionRequest {
    /// Decision that replaces it, if any.
    #[serde(rename = "supersededBy", skip_serializing_if = "Option::is_none")]
    pub superseded_by: Option<String>,
}

/// Body of `POST /applications/{id}/sync` (approver). It may be left out.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SyncApplicationRequest {
    /// Only preview what would change: the execution has the preview step alone and applies nothing. Default false.
    #[serde(rename = "dryRun", skip_serializing_if = "Option::is_none")]
    pub dry_run: Option<bool>,
    /// Also delete resources that left the desired state. Default false.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prune: Option<bool>,
    /// Branch, tag or SHA to sync; omitted syncs the source's revision.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
}

/// When the application syncs without an execution (Argo CD's `syncPolicy`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SyncPolicy {
    /// Sync on its own when out of sync, as the system user: the only way anything reaches the cluster without an approval.
    pub automated: bool,
    /// Create the destination namespace when it is missing.
    #[serde(rename = "createNamespace")]
    pub create_namespace: bool,
    /// Automated syncs also delete resources that left the desired state.
    pub prune: bool,
    /// Attempts of a failed automated sync before it waits for a new revision; 0 means 3.
    #[serde(rename = "retryLimit")]
    pub retry_limit: i64,
    /// Automated syncs also undo changes made to the cluster by hand, not only new commits.
    #[serde(rename = "selfHeal")]
    pub self_heal: bool,
}

/// The sync policy in an application's create or update body; every field
/// may be left out (false, and 3 retries).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SyncPolicyInput {
    /// Sync on its own when out of sync (an admin's explicit choice).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub automated: Option<bool>,
    /// Create the destination namespace when it is missing.
    #[serde(rename = "createNamespace", skip_serializing_if = "Option::is_none")]
    pub create_namespace: Option<bool>,
    /// Automated syncs also delete resources that left the desired state.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prune: Option<bool>,
    /// Attempts of a failed automated sync before it waits for a new revision; 0 or null means 3.
    #[serde(rename = "retryLimit", skip_serializing_if = "Option::is_none")]
    pub retry_limit: Option<i64>,
    /// Automated syncs also undo changes made to the cluster by hand.
    #[serde(rename = "selfHeal", skip_serializing_if = "Option::is_none")]
    pub self_heal: Option<bool>,
}

string_enum! {
    /// How the live state compares with the desired state. An application is
    /// `synced`, `out_of_sync` or `unknown`; a resource is also `missing`
    /// (desired, not in the cluster) or `extraneous` (in the cluster, no
    /// longer desired: a sync with prune deletes it).
    pub enum SyncStatus {
        Synced = "synced",
        OutOfSync = "out_of_sync",
        Missing = "missing",
        Extraneous = "extraneous",
        Unknown = "unknown",
    }
}

/// Response of `GET /system/status`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SystemStatus {
    /// One entry per backing service.
    pub services: Vec<ServiceHealth>,
    /// When the gateway process started.
    #[serde(rename = "startedAt")]
    pub started_at: DateTime<Utc>,
    /// `ok` when every service is serving, `degraded` otherwise.
    pub status: String,
    /// Seconds since the gateway started.
    #[serde(rename = "uptimeSeconds")]
    pub uptime_seconds: i64,
    /// Gateway version.
    pub version: String,
}

/// TL;DR first, deep dive underneath.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Understanding {
    /// Architecture description.
    pub architecture: String,
    /// Commit the understanding was generated from.
    #[serde(rename = "commitSha")]
    pub commit_sha: String,
    /// When it was generated.
    #[serde(rename = "generatedAt")]
    pub generated_at: DateTime<Utc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub maturity: Option<MaturityScore>,
    /// Project id.
    #[serde(rename = "projectId")]
    pub project_id: String,
    /// Ordered hops a request takes through the system.
    #[serde(rename = "requestFlow")]
    pub request_flow: Vec<String>,
    /// Sections in display order.
    pub sections: Vec<UnderstandingSection>,
    /// Technology stack display names.
    pub stack: Vec<String>,
    /// One-line summary.
    pub tldr: String,
}

/// One section of the deep-dive understanding.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UnderstandingSection {
    /// Bullet items.
    pub items: Vec<String>,
    /// Stable key, e.g. `datastores`.
    pub key: String,
    /// Short summary.
    pub summary: String,
    /// Section title.
    pub title: String,
}

/// Body of `PATCH /workspaces/{id}/data-controls`. Omitted fields keep their value.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdateDataControlsRequest {
    /// 0–3650; 0 keeps forever.
    #[serde(rename = "auditRetentionDays", skip_serializing_if = "Option::is_none")]
    pub audit_retention_days: Option<i64>,
    /// `none`, `session` or `persistent`.
    #[serde(rename = "codeCache", skip_serializing_if = "Option::is_none")]
    pub code_cache: Option<String>,
    /// 1–8760.
    #[serde(rename = "codeCacheTtlHours", skip_serializing_if = "Option::is_none")]
    pub code_cache_ttl_hours: Option<i64>,
    /// `off` or `changed_lines`.
    #[serde(rename = "codeToModel", skip_serializing_if = "Option::is_none")]
    pub code_to_model: Option<String>,
    /// Keep only short excerpts in semantic chunks.
    #[serde(rename = "minimalChunks", skip_serializing_if = "Option::is_none")]
    pub minimal_chunks: Option<bool>,
    /// `off` or `claude`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reasoner: Option<String>,
}

/// Body of `PATCH /diagrams/{id}`: every field is optional, at least one must be set.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdateDiagramRequest {
    /// Replaces the Mermaid source (`source` becomes `mermaid`); the spec is kept as is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mermaid: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spec: Option<DiagramSpec>,
    /// New title.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

/// Body of `PATCH /workspaces/{id}/members/{userId}`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdateMemberRoleRequest {
    #[serde(rename = "overrideRole", skip_serializing_if = "Option::is_none")]
    pub override_role: Option<Role>,
}

/// Body of `PATCH /policies/{actionType}`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdatePolicyRequest {
    /// New decision.
    pub decision: PolicyDecision,
}

/// Body of `PATCH /settings`. Either part may be omitted; within a part,
/// omitted fields keep their current value.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdateSettingsRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub intelligence: Option<IntelligenceSettingsPatch>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub knowledge: Option<KnowledgeSettingsPatch>,
}

/// Body of `POST /applications` and `PUT /applications/{id}` (admin). An
/// update replaces every field.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpsertApplicationRequest {
    /// Cluster it deploys to.
    #[serde(rename = "clusterId")]
    pub cluster_id: String,
    /// Name, unique within the project.
    pub name: String,
    /// Destination namespace; null uses the cluster's default namespace.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub namespace: Option<String>,
    /// Project it belongs to.
    #[serde(rename = "projectId")]
    pub project_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<ApplicationSourceInput>,
    #[serde(rename = "syncPolicy", skip_serializing_if = "Option::is_none")]
    pub sync_policy: Option<SyncPolicyInput>,
}

/// Body of `POST /clusters` and `PUT /clusters/{id}` (admin). Store the
/// kubeconfig as a workspace secret first and name it here; the cluster is
/// reached once on save and the answer says whether it connected.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpsertClusterRequest {
    /// Context inside the kubeconfig; null uses its current context.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context: Option<String>,
    /// Namespace for resources that name none.
    #[serde(rename = "defaultNamespace", skip_serializing_if = "Option::is_none")]
    pub default_namespace: Option<String>,
    /// Name of the workspace secret that holds the kubeconfig (YAML).
    #[serde(rename = "kubeconfigSecret")]
    pub kubeconfig_secret: String,
    /// Name shown in the workspace.
    pub name: String,
    /// Only watch and write these namespaces; null or empty watches the whole cluster.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub namespaces: Option<Vec<String>>,
}

/// Body of `POST /projects/{id}/environments` and `PUT /environments/{id}` (admin).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpsertEnvironmentRequest {
    /// Promote here automatically when the previous stage succeeds.
    #[serde(rename = "autoPromote", skip_serializing_if = "Option::is_none")]
    pub auto_promote: Option<bool>,
    /// Deployer settings; unknown keys are refused by name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub config: Option<BTreeMap<String, String>>,
    /// Path polled on `url` after a deploy.
    #[serde(rename = "healthPath", skip_serializing_if = "Option::is_none")]
    pub health_path: Option<String>,
    /// Deployer kind.
    pub kind: String,
    /// Name, unique within the project.
    pub name: String,
    /// Promotion order, 0 first. Omitted: a new environment goes last, an edited one stays where it is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position: Option<i64>,
    /// Production semantics.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub protected: Option<bool>,
    /// Registry its images come from; null uses the workspace default.
    #[serde(rename = "registryId", skip_serializing_if = "Option::is_none")]
    pub registry_id: Option<String>,
    /// Where the environment is reachable.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// Body of `POST /registries` and `PUT /registries/{id}` (admin).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpsertRegistryRequest {
    /// `github_token`, `oidc` or `secret`; `ghcr` defaults to `github_token`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auth: Option<String>,
    /// Registry host; `ghcr` and `dockerhub` have a default.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    /// Make it the workspace default (the previous default loses the flag).
    #[serde(rename = "isDefault", skip_serializing_if = "Option::is_none")]
    pub is_default: Option<bool>,
    /// `ghcr`, `dockerhub`, `acr`, `ecr`, `gar` or `generic`.
    pub kind: String,
    /// Name shown in the workspace.
    pub name: String,
    /// Org, user or project path images are pushed under.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub namespace: Option<String>,
    /// Name of a workspace secret (for `auth: secret`).
    #[serde(rename = "passwordSecret", skip_serializing_if = "Option::is_none")]
    pub password_secret: Option<String>,
    /// Name of a workspace secret (for `auth: secret`).
    #[serde(rename = "usernameSecret", skip_serializing_if = "Option::is_none")]
    pub username_secret: Option<String>,
}

/// A signed-in GitHub account.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct User {
    /// Avatar image URL.
    #[serde(rename = "avatarUrl")]
    pub avatar_url: String,
    /// First sign-in.
    #[serde(rename = "createdAt")]
    pub created_at: DateTime<Utc>,
    /// Primary verified email, when the OAuth grant allowed reading it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    /// GitHub host the user signed in to (`github.com` or a GHES host).
    #[serde(rename = "githubHost")]
    pub github_host: String,
    /// GitHub numeric id.
    #[serde(rename = "githubId")]
    pub github_id: i64,
    /// User id.
    pub id: String,
    /// GitHub login.
    pub login: String,
    /// Display name, when set on the profile.
    pub name: String,
}

/// One vulnerable dependency.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Vulnerability {
    /// The version the manifest names; null when the source does not say.
    #[serde(rename = "currentVersion", skip_serializing_if = "Option::is_none")]
    pub current_version: Option<String>,
    /// CVE id; null when the advisory has none.
    #[serde(rename = "cveId", skip_serializing_if = "Option::is_none")]
    pub cve_id: Option<String>,
    /// When it was detected; null when the source does not say (OSV lookups).
    #[serde(rename = "detectedAt", skip_serializing_if = "Option::is_none")]
    pub detected_at: Option<DateTime<Utc>>,
    /// `npm` | `pip` | `cargo` | `go` | `maven` | `nuget` | `composer` | `rubygems` | `actions` | ...
    pub ecosystem: String,
    /// Number of an open pull request that fixes it; null when there is none.
    #[serde(rename = "fixPullRequest", skip_serializing_if = "Option::is_none")]
    pub fix_pull_request: Option<i64>,
    /// First version with the fix; null when no fixed version exists yet.
    #[serde(rename = "fixedVersion", skip_serializing_if = "Option::is_none")]
    pub fixed_version: Option<String>,
    /// GHSA id when there is one, else the advisory's own id.
    pub id: String,
    /// Manifest that names the package; null when the source does not say.
    #[serde(rename = "manifestPath", skip_serializing_if = "Option::is_none")]
    pub manifest_path: Option<String>,
    /// Package name.
    pub package: String,
    /// `runtime` | `development`; null when the source does not say.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
    /// `critical` | `high` | `medium` | `low` | `unknown`.
    pub severity: String,
    /// `dependabot` | `osv`.
    pub source: String,
    /// What is wrong, in a line.
    pub summary: String,
    /// The advisory or the alert on GitHub; null when there is no page for it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Versions the advisory affects; null when the source does not say.
    #[serde(rename = "vulnerableRange", skip_serializing_if = "Option::is_none")]
    pub vulnerable_range: Option<String>,
}

/// Response of `POST /webhooks/github`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WebhookAck {
    /// The `X-GitHub-Event` that was delivered.
    pub event: String,
    /// What the gateway did with it: `recorded`, `removed`, `synced`, `scan_started`, `ignored`.
    pub outcome: String,
}

/// One tenant: a personal account or an organisation installation.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Workspace {
    /// Avatar image URL.
    #[serde(rename = "avatarUrl")]
    pub avatar_url: String,
    /// When the workspace was created.
    #[serde(rename = "createdAt")]
    pub created_at: DateTime<Utc>,
    /// GitHub host.
    #[serde(rename = "githubHost")]
    pub github_host: String,
    /// Workspace id; send it as `X-Sdi-Workspace` (or `?workspace=`).
    pub id: String,
    /// GitHub App installation id; null for personal workspaces.
    #[serde(rename = "installationId", skip_serializing_if = "Option::is_none")]
    pub installation_id: Option<i64>,
    /// Personal or organisation.
    pub kind: WorkspaceKind,
    /// Number of synced members (1 for personal workspaces).
    #[serde(rename = "memberCount")]
    pub member_count: i64,
    /// The caller's effective role.
    #[serde(rename = "myRole")]
    pub my_role: Role,
    /// Display name.
    pub name: String,
    /// Number of connected projects.
    #[serde(rename = "projectCount")]
    pub project_count: i64,
    /// Repositories the installation grants: `all` or `selected`; null for personal workspaces.
    #[serde(rename = "repositorySelection", skip_serializing_if = "Option::is_none")]
    pub repository_selection: Option<String>,
    /// GitHub login of the org or user.
    pub slug: String,
}

/// Response of `DELETE /workspaces/{id}`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WorkspaceDeleted {
    /// Rows removed per service and entity.
    pub deleted: BTreeMap<String, BTreeMap<String, i64>>,
    /// The deleted workspace.
    #[serde(rename = "workspaceId")]
    pub workspace_id: String,
}

string_enum! {
    /// A user's own account, or a GitHub organisation with the app installed.
    pub enum WorkspaceKind {
        Unspecified = "unspecified",
        Personal = "personal",
        Organization = "organization",
    }
}

/// A word of the API as a person reads it: `waiting_for_approval` is "Waiting for approval".
pub fn humanize(word: &str) -> String {
    let mut text = word.replace(['_', '-'], " ");
    if let Some(first) = text.get_mut(0..1) {
        first.make_ascii_uppercase();
    }
    text
}
