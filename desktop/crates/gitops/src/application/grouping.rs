//! Which resources somebody should look at, and in which order the rest stands.

use std::cmp::Ordering;

use sdi_client::models::{HealthStatus, ResourceDiff, ResourceStatus, SyncStatus};

/// Kinds in the order a sync applies them, what others need first. Others follow by name.
const KINDS: [&str; 30] = [
    "Namespace",
    "NetworkPolicy",
    "ResourceQuota",
    "LimitRange",
    "PodDisruptionBudget",
    "ServiceAccount",
    "Secret",
    "ConfigMap",
    "StorageClass",
    "PersistentVolume",
    "PersistentVolumeClaim",
    "CustomResourceDefinition",
    "ClusterRole",
    "ClusterRoleBinding",
    "Role",
    "RoleBinding",
    "Service",
    "DaemonSet",
    "Pod",
    "ReplicationController",
    "ReplicaSet",
    "Deployment",
    "HorizontalPodAutoscaler",
    "StatefulSet",
    "Job",
    "CronJob",
    "IngressClass",
    "Ingress",
    "HTTPRoute",
    "APIService",
];

/// What makes a resource the same one everywhere, as the service tracks it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key {
    group: String,
    pub kind: String,
    namespace: Option<String>,
    pub name: String,
}

impl Key {
    pub fn of(resource: &ResourceStatus) -> Self {
        Self {
            group: resource.group.clone(),
            kind: resource.kind.clone(),
            namespace: resource.namespace.clone().filter(|n| !n.is_empty()),
            name: resource.name.clone(),
        }
    }

    pub fn of_diff(diff: &ResourceDiff) -> Self {
        Self {
            group: diff.group.clone(),
            kind: diff.kind.clone(),
            namespace: diff.namespace.clone().filter(|n| !n.is_empty()),
            name: diff.name.clone(),
        }
    }
}

/// How urgent a resource is, the worst first; `None` when it is in order. A hook is no part of the
/// state, and what somebody suspended is as they wanted it.
fn urgency(resource: &ResourceStatus) -> Option<u8> {
    let differs = !resource.hook && resource.sync_status != SyncStatus::Synced;
    match resource.health_status {
        Some(HealthStatus::Degraded) => Some(0),
        Some(HealthStatus::Missing) => Some(1),
        _ if differs => Some(match resource.sync_status {
            SyncStatus::Missing => 1,
            SyncStatus::Extraneous => 3,
            _ => 2,
        }),
        Some(HealthStatus::Progressing) => Some(4),
        Some(HealthStatus::Unknown) => Some(5),
        _ => None,
    }
}

fn rank(kind: &str) -> usize {
    KINDS.iter().position(|k| *k == kind).unwrap_or(KINDS.len())
}

fn in_order(a: &ResourceStatus, b: &ResourceStatus) -> Ordering {
    rank(&a.kind)
        .cmp(&rank(&b.kind))
        .then_with(|| a.kind.cmp(&b.kind))
        .then_with(|| a.namespace.cmp(&b.namespace))
        .then_with(|| a.name.cmp(&b.name))
}

/// Those with every typed word in their kind, name or namespace: first the ones to look at, worst
/// first, then the ones in order, kind by kind.
pub fn split<'a>(resources: &'a [ResourceStatus], typed: &str) -> (Vec<&'a ResourceStatus>, Vec<&'a ResourceStatus>) {
    let typed = typed.to_lowercase();
    let has = |resource: &&ResourceStatus| {
        let namespace = resource.namespace.as_deref().unwrap_or_default();
        let all = format!("{} {} {namespace}", resource.kind, resource.name).to_lowercase();
        typed.split_whitespace().all(|word| all.contains(word))
    };
    let (mut look, mut fine): (Vec<_>, Vec<_>) = resources.iter().filter(has).partition(|r| urgency(r).is_some());
    look.sort_by(|a, b| urgency(a).cmp(&urgency(b)).then_with(|| in_order(a, b)));
    fine.sort_by(|a, b| in_order(a, b));
    (look, fine)
}

/// "3 differ from Git, 1 is not healthy", about those to look at.
pub fn summary(look: &[&ResourceStatus]) -> String {
    let differ = look
        .iter()
        .filter(|r| !r.hook && r.sync_status != SyncStatus::Synced)
        .count();
    let unwell = look
        .iter()
        .filter(|r| r.health_status == Some(HealthStatus::Degraded))
        .count();
    let count = |n: usize, one: &str, many: &str| match n {
        0 => None,
        1 => Some(format!("1 {one}")),
        n => Some(format!("{n} {many}")),
    };
    let parts: Vec<String> = [
        count(differ, "differs from Git", "differ from Git"),
        count(unwell, "is not healthy", "are not healthy"),
    ]
    .into_iter()
    .flatten()
    .collect();
    parts.join(", ")
}

/// Why it is listed as one to look at: what its health check said, else what a sync does about it.
pub fn why(resource: &ResourceStatus) -> &str {
    match resource.health_message.as_deref().map(str::trim) {
        Some(message) if !message.is_empty() => message,
        _ if resource.hook => "",
        _ => match resource.sync_status {
            SyncStatus::Missing => "A sync creates it",
            SyncStatus::Extraneous => "A sync that prunes deletes it",
            SyncStatus::OutOfSync => "A sync changes it",
            _ => "",
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resource(kind: &str, name: &str, sync: SyncStatus, health: Option<HealthStatus>) -> ResourceStatus {
        ResourceStatus {
            kind: kind.into(),
            name: name.into(),
            sync_status: sync,
            health_status: health,
            ..Default::default()
        }
    }

    fn names(resources: &[&ResourceStatus]) -> Vec<String> {
        resources.iter().map(|r| r.name.clone()).collect()
    }

    #[test]
    fn the_worst_is_first_and_the_rest_is_in_the_order_of_a_sync() {
        use HealthStatus::*;
        let mut hook = resource("Job", "migrate", SyncStatus::OutOfSync, Some(Healthy));
        hook.hook = true;
        let all = [
            resource("Ingress", "web", SyncStatus::Synced, Some(Healthy)),
            resource("Service", "web", SyncStatus::Extraneous, None),
            resource("ConfigMap", "flags", SyncStatus::OutOfSync, None),
            resource("Deployment", "api", SyncStatus::Synced, Some(Degraded)),
            resource("CronJob", "nightly", SyncStatus::Synced, Some(Suspended)),
            resource("Widget", "z", SyncStatus::Synced, None),
            hook,
            resource("Namespace", "shop", SyncStatus::Synced, None),
            resource("Deployment", "worker", SyncStatus::Synced, Some(Progressing)),
        ];
        let (look, fine) = split(&all, "");
        assert_eq!(names(&look), ["api", "flags", "web", "worker"]);
        assert_eq!(names(&fine), ["shop", "migrate", "nightly", "web", "z"]);
        assert_eq!(summary(&look), "2 differ from Git, 1 is not healthy");
        let (look, fine) = split(&all, "deploy WORK");
        assert_eq!((names(&look), fine.len()), (vec!["worker".to_owned()], 0));
        assert_eq!(summary(&look), "");
    }

    #[test]
    fn a_resource_says_why_it_is_listed() {
        let mut resource = resource("Service", "web", SyncStatus::Extraneous, None);
        assert_eq!(why(&resource), "A sync that prunes deletes it");
        resource.health_message = Some("No endpoints".into());
        assert_eq!(why(&resource), "No endpoints");
    }

    #[test]
    fn a_resource_and_its_diff_have_the_same_key() {
        let resource = resource("Deployment", "api", SyncStatus::Synced, None);
        let diff = ResourceDiff {
            kind: "Deployment".into(),
            name: "api".into(),
            // The two calls write "none" in two ways.
            namespace: Some(String::new()),
            ..Default::default()
        };
        assert_eq!(Key::of(&resource), Key::of_diff(&diff));
    }
}
