//! What the states of applications, resources, operations and clusters are called, and how loud each
//! of them is. The words are Argo CD's where people know them from there.

use gpui::SharedString;
use sdi_client::models::{
    Application, ApplicationOperation, ClusterStatus, HealthStatus, OperationKind, OperationPhase, Role, SourceType,
    SyncPolicy, SyncStatus,
};
use sdi_ui::parts::{Status, Tone};
use sdi_ui::{needs, words};

/// Word, tone, and what it means.
pub fn sync_look(status: SyncStatus) -> (&'static str, Tone, &'static str) {
    match status {
        SyncStatus::Synced => ("Synced", Tone::Good, "The cluster runs what Git says."),
        SyncStatus::OutOfSync => ("Out of sync", Tone::Warn, "The cluster differs from Git."),
        SyncStatus::Missing => (
            "Missing",
            Tone::Warn,
            "Git has it and the cluster does not. A sync creates it.",
        ),
        SyncStatus::Extraneous => (
            "Not in Git",
            Tone::Warn,
            "It left Git and is still in the cluster. A sync that prunes deletes it.",
        ),
        SyncStatus::Unknown | SyncStatus::Unrecognized => {
            ("Not compared", Tone::Quiet, "The last comparison did not finish.")
        }
    }
}

pub fn sync(status: SyncStatus) -> Status {
    let (word, tone, tip) = sync_look(status);
    Status::new(word, tone).tip(tip)
}

/// Word, tone, and whether it moves.
pub fn health_look(status: HealthStatus) -> (&'static str, Tone, bool) {
    match status {
        HealthStatus::Healthy => ("Healthy", Tone::Good, false),
        HealthStatus::Progressing => ("Progressing", Tone::Accent, true),
        HealthStatus::Degraded => ("Degraded", Tone::Bad, false),
        HealthStatus::Suspended => ("Suspended", Tone::Quiet, false),
        HealthStatus::Missing => ("Not running", Tone::Warn, false),
        HealthStatus::Unknown | HealthStatus::Unrecognized => ("Health unknown", Tone::Quiet, false),
    }
}

pub fn health(status: HealthStatus, why: Option<&str>) -> Status {
    let (word, tone, busy) = health_look(status);
    let status = Status::new(word, tone).busy(busy);
    match why.filter(|why| !why.trim().is_empty()) {
        Some(why) => status.tip(why.to_owned()),
        None => status,
    }
}

pub fn cluster(status: ClusterStatus) -> Status {
    match status {
        ClusterStatus::Connected => Status::new("Connected", Tone::Good),
        ClusterStatus::Unreachable => Status::new("Unreachable", Tone::Bad),
        ClusterStatus::Unknown | ClusterStatus::Unrecognized => Status::new("Not reached yet", Tone::Quiet),
    }
}

/// How an entry of the history ended.
pub fn phase(phase: OperationPhase) -> Status {
    let (word, tone, busy) = match phase {
        OperationPhase::Running => ("Running", Tone::Accent, true),
        OperationPhase::Terminating => ("Stopping", Tone::Warn, true),
        OperationPhase::Succeeded => ("Succeeded", Tone::Good, false),
        OperationPhase::Failed => ("Failed", Tone::Bad, false),
        OperationPhase::Error => ("Error", Tone::Bad, false),
        OperationPhase::Unknown | OperationPhase::Unrecognized => ("Unknown", Tone::Quiet, false),
    };
    Status::new(word, tone).busy(busy)
}

/// The operation that has not ended: a second one would be refused until it has.
pub fn running(application: &Application) -> Option<&ApplicationOperation> {
    let operation = application.operation.as_ref()?;
    let runs = matches!(operation.phase, OperationPhase::Running | OperationPhase::Terminating);
    (runs && operation.finished_at.is_none()).then_some(operation)
}

/// What an operation is called: "sync", "rollback".
pub fn noun(kind: OperationKind) -> &'static str {
    match kind {
        OperationKind::Sync => "sync",
        OperationKind::Rollback => "rollback",
        OperationKind::Unknown | OperationKind::Unrecognized => "operation",
    }
}

/// What an operation that runs is doing.
pub fn doing(operation: &ApplicationOperation) -> &'static str {
    match (operation.phase, operation.kind) {
        (OperationPhase::Terminating, _) => "Stopping",
        (_, OperationKind::Rollback) => "Rolling back",
        _ => "Syncing",
    }
}

/// How an application compares with Git, or what is being done about it.
pub fn state(application: &Application) -> Status {
    match running(application) {
        Some(operation) => Status::new(doing(operation), Tone::Accent).busy(true),
        None => sync(application.sync_status),
    }
}

/// "3 of 14", where some differ.
pub fn differing(application: &Application) -> Option<String> {
    let differs = application.sync_status == SyncStatus::OutOfSync && application.out_of_sync_count > 0;
    differs.then(|| {
        format!(
            "{} of {}",
            words::number(application.out_of_sync_count),
            words::number(application.resource_count)
        )
    })
}

/// `production / shop`, or the cluster alone when its own namespace is meant.
pub fn destination(application: &Application) -> String {
    match application.namespace.as_deref().filter(|n| !n.is_empty()) {
        Some(namespace) => format!("{} / {namespace}", application.cluster_name),
        None => application.cluster_name.clone(),
    }
}

/// What an application that syncs by itself does without being asked, for a tooltip.
pub fn automation(policy: &SyncPolicy) -> Option<String> {
    policy.automated.then(|| {
        let mut words = String::from("Every new commit is synced without an approval.");
        if policy.self_heal {
            words += " Changes made to the cluster by hand are undone.";
        }
        if policy.prune {
            words += " What left Git is deleted.";
        }
        words
    })
}

/// How a source becomes manifests: its name, and what it reads.
pub fn source_type(kind: Option<SourceType>) -> (&'static str, &'static str) {
    match kind {
        Some(SourceType::Directory) => ("Folder", "Every YAML and JSON file in the folder is applied as it is."),
        Some(SourceType::Kustomize) => ("Kustomize", "Builds the kustomization.yaml in the folder."),
        Some(SourceType::Helm) => ("Helm", "Renders the Chart.yaml in the folder with its values."),
        Some(SourceType::Unrecognized) | None => (
            "Automatic",
            "A kustomization.yaml makes it Kustomize, a Chart.yaml Helm, anything else a folder.",
        ),
    }
}

/// Why nobody can ask for a sync or a rollback now.
pub fn busy(application: &Application) -> Option<SharedString> {
    let operation = running(application)?;
    Some(format!("A {} is running. Wait until it has ended.", noun(operation.kind)).into())
}

pub fn sync_off(application: &Application, cx: &gpui::App) -> Option<SharedString> {
    needs(Role::Approver, cx).or_else(|| busy(application))
}

/// The service refuses a rollback of an application that syncs by itself: the next comparison would
/// put the current state back.
pub fn rollback_off(application: &Application, cx: &gpui::App) -> Option<SharedString> {
    sync_off(application, cx).or_else(|| {
        application.sync_policy.automated.then(|| {
            "No rollback while it syncs by itself: the next comparison would undo it. Turn that off in the settings first."
                .into()
        })
    })
}

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;

    fn with(phase: OperationPhase, ended: bool) -> Application {
        Application {
            operation: Some(ApplicationOperation {
                phase,
                kind: OperationKind::Rollback,
                finished_at: ended.then(Utc::now),
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    #[test]
    fn only_what_has_not_ended_is_running() {
        assert!(running(&Application::default()).is_none());
        assert!(running(&with(OperationPhase::Succeeded, true)).is_none());
        assert!(running(&with(OperationPhase::Running, true)).is_none());
        let application = with(OperationPhase::Running, false);
        assert_eq!(running(&application).map(doing), Some("Rolling back"));
        assert!(busy(&application).is_some_and(|why| why.contains("rollback")));
        assert_eq!(
            running(&with(OperationPhase::Terminating, false)).map(doing),
            Some("Stopping")
        );
    }

    #[test]
    fn the_count_is_said_only_where_something_differs() {
        let mut application = Application {
            sync_status: SyncStatus::OutOfSync,
            out_of_sync_count: 3,
            resource_count: 1400,
            ..Default::default()
        };
        assert_eq!(differing(&application).as_deref(), Some("3 of 1,400"));
        application.sync_status = SyncStatus::Unknown;
        assert_eq!(differing(&application), None);
    }

    #[test]
    fn a_policy_says_only_what_it_does() {
        let mut policy = SyncPolicy {
            self_heal: true,
            prune: true,
            ..Default::default()
        };
        assert_eq!(automation(&policy), None);
        policy.automated = true;
        policy.prune = false;
        let words = automation(&policy).unwrap_or_default();
        assert!(words.contains("undone") && !words.contains("deleted"));
    }
}
