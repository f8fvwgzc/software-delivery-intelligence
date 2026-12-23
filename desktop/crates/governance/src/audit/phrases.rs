//! The words of the audit trail: what an action was, what it was about, and where that is.

use gpui::SharedString;
use sdi_client::models::{AuditEntry, humanize};
use sdi_ui::{ProjectTab, Route};

/// What the trail can be narrowed to: the start of the action, and our word.
pub const FAMILIES: [(&str, &str); 23] = [
    ("", "Everything"),
    ("approval.", "Approvals"),
    ("execution.", "Executions"),
    ("deployment.", "Deployments"),
    ("application.", "Applications"),
    ("environment.", "Environments"),
    ("cluster.", "Clusters"),
    ("registry.", "Registries"),
    ("project.", "Projects"),
    ("proposal.", "Proposals"),
    ("decision.", "Decisions"),
    ("review.", "Reviews"),
    ("finding.", "Findings"),
    ("pull_request.", "Merges"),
    ("policy.", "Policies"),
    ("identity.", "Permissions"),
    ("secret.", "Secrets"),
    ("member", "Members"),
    ("settings.", "Settings"),
    ("data", "Data and privacy"),
    ("file.", "Files read"),
    ("workspace.", "Workspace"),
    ("auth.", "Sessions"),
];

const ACTIONS: [(&str, &str); 63] = [
    ("application.auto_sync", "Synced an application by itself"),
    ("application.delete", "Removed an application"),
    ("application.refresh", "Compared an application"),
    ("application.rollback", "Rolled an application back"),
    ("application.sync", "Synced an application"),
    ("application.upsert", "Saved an application"),
    ("approval.decide", "Decided an approval"),
    ("auth.logout", "Signed out"),
    ("cluster.delete", "Removed a cluster"),
    ("cluster.upsert", "Saved a cluster"),
    ("data.delete", "Deleted data"),
    ("data.export", "Exported the data"),
    ("data.purge", "Emptied the code cache"),
    ("data_controls.update", "Changed the data controls"),
    ("decision.create", "Recorded a decision"),
    ("decision.supersede", "Replaced a decision"),
    ("deployment.promote", "Promoted a release"),
    ("deployment.record", "Recorded a deployment"),
    ("deployment.rollback", "Rolled an environment back"),
    ("diagram.delete", "Deleted a diagram"),
    ("diagram.generate", "Drew a diagram"),
    ("diagram.update", "Changed a diagram"),
    ("document.generate", "Wrote a document"),
    ("environment.delete", "Deleted an environment"),
    ("environment.upsert", "Saved an environment"),
    ("execution.cancel", "Cancelled an execution"),
    ("execution.create", "Created an execution"),
    ("execution.resolve", "Resolved a blocked execution"),
    ("execution.start", "Started an execution"),
    ("file.read", "Read a file"),
    ("finding.decide", "Decided a finding"),
    ("identity.grant", "Gave a permission"),
    ("impact.analyze", "Asked what a change touches"),
    ("member.override", "Changed a role"),
    ("members.sync", "Read the members from GitHub"),
    ("policy.update", "Changed a policy"),
    ("pr.read", "Read a pull request"),
    ("project.connect", "Connected a project"),
    ("project.delete", "Deleted a project's data"),
    ("project.disconnect", "Disconnected a project"),
    ("project.mode", "Changed a project's mode"),
    ("proposal.accept", "Accepted a proposal"),
    ("proposal.generate", "Asked for a proposal"),
    ("proposal.negotiate", "Negotiated a proposal"),
    ("proposal.pull_request", "Opened a pull request"),
    ("proposal.reject", "Rejected a proposal"),
    ("pull_request.merge_requested", "Asked for a merge"),
    ("question.answer", "Answered a question"),
    ("reasoner_key.set", "Changed the model's API key"),
    ("registry.delete", "Removed a registry"),
    ("registry.upsert", "Saved a registry"),
    ("release.create", "Created a release"),
    ("review.fix_drafted", "Drafted a fix"),
    ("review.fixes_requested", "Asked to commit fixes"),
    ("review.publish", "Published a review"),
    ("review.start", "Started a review"),
    ("scan.start", "Started a scan"),
    ("secret.delete", "Deleted a secret"),
    ("secret.resolve", "Used a secret"),
    ("secret.set", "Stored a secret"),
    ("security.dependabot_requested", "Asked to turn Dependabot on"),
    ("settings.reasoner_test", "Tested the language model"),
    ("settings.update", "Changed the settings"),
];

/// What was done, as a sentence without its subject.
pub fn did(action: &str) -> SharedString {
    ACTIONS.iter().find(|(known, _)| *known == action).map_or_else(
        || humanize(&action.replace('.', " ")).into(),
        |(_, words)| (*words).into(),
    )
}

fn is_uuid(id: &str) -> bool {
    id.len() == 36 && id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
}

/// What it was done to: a name where there is one, else what kind of thing it was.
/// `project` knows the names of projects.
pub fn about(entry: &AuditEntry, project: impl Fn(&str) -> Option<String>) -> String {
    let id = entry.entity_id.as_str();
    match entry.entity.as_str() {
        // The action says it already.
        "session" | "settings" | "workspace" | "" => String::new(),
        "project" => project(id).unwrap_or_else(|| "A project".into()),
        // Where one project does not go without saying, its id stands before the number.
        "pull_request" => match id.rsplit(['#', '/', ':']).next() {
            Some(number) if !number.is_empty() && !is_uuid(number) => format!("#{number}"),
            _ => String::new(),
        },
        "policy" | "secret" | "file" if !id.is_empty() => id.into(),
        // An id says nothing to people, and the action has named the kind of thing.
        _ if id.is_empty() || is_uuid(id) => String::new(),
        kind => format!("{} {id}", humanize(kind)),
    }
}

/// Where the thing is now. `known` says whether a project is still connected.
pub fn place(entry: &AuditEntry, known: impl Fn(&str) -> bool) -> Option<Route> {
    let id = entry.entity_id.clone();
    let named = !id.is_empty();
    Some(match entry.entity.as_str() {
        "project" if known(&id) => Route::project(id, ProjectTab::Understanding),
        "proposal" if named => Route::proposal(id),
        "execution" if named => Route::execution(id),
        "review" if named => Route::review(id),
        "approval" => Route::Approvals,
        "decision" => Route::Decisions,
        "policy" | "identity" => Route::Policies,
        "secret" => Route::Secrets,
        "registry" => Route::Registries,
        "cluster" => Route::Clusters,
        "member" => Route::Members,
        "settings" => Route::Settings,
        _ => return None,
    })
}

/// The status of a request that was refused: the gateway writes `http 403` where nothing came of it.
pub fn refused(detail: &str) -> Option<&'static str> {
    let status = detail.strip_prefix("http ")?;
    Some(match status {
        "403" => "Not allowed",
        "404" => "Not found",
        "409" | "412" => "Not possible at that time",
        "400" | "422" => "Not accepted",
        "429" => "Too often",
        _ => "Failed",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(entity: &str, id: &str) -> AuditEntry {
        AuditEntry {
            entity: entity.into(),
            entity_id: id.into(),
            ..Default::default()
        }
    }

    #[test]
    fn every_action_has_a_sentence_and_a_new_one_its_own_words() {
        assert_eq!(did("deployment.promote"), "Promoted a release");
        assert_eq!(did("queue.drain_all"), "Queue drain all");
        let mut sorted = ACTIONS.map(|(action, _)| action);
        sorted.sort_unstable();
        sorted.windows(2).for_each(|two| assert_ne!(two[0], two[1]));
    }

    #[test]
    fn every_action_is_in_a_family_or_in_everything() {
        // What starts no family can only be found under "Everything".
        let lost: Vec<_> = ACTIONS
            .iter()
            .filter(|(action, _)| !FAMILIES.iter().skip(1).any(|(start, _)| action.starts_with(start)))
            .map(|(action, _)| action.split('.').next().unwrap_or_default())
            .collect();
        assert_eq!(
            lost,
            [
                "diagram",
                "diagram",
                "diagram",
                "document",
                "impact",
                "pr",
                "question",
                "reasoner_key",
                "release",
                "scan",
                "security"
            ]
        );
    }

    #[test]
    fn a_thing_is_named_as_well_as_it_can_be() {
        let project = |id: &str| (id == "p1").then(|| "web".to_owned());
        assert_eq!(about(&entry("project", "p1"), project), "web");
        assert_eq!(about(&entry("project", "gone"), project), "A project");
        assert_eq!(about(&entry("policy", "deploy.staging"), project), "deploy.staging");
        assert_eq!(about(&entry("pull_request", "214"), project), "#214");
        let id = "01a17149-d158-70aa-997c-05eda9ffd9c0";
        assert_eq!(about(&entry("execution", id), project), "");
        assert_eq!(about(&entry("settings", ""), project), "");
    }

    #[test]
    fn only_what_is_still_there_is_led_to() {
        assert!(place(&entry("project", "gone"), |_| false).is_none());
        assert!(place(&entry("proposal", ""), |_| true).is_none());
        assert_eq!(place(&entry("policy", "x"), |_| true), Some(Route::Policies));
    }

    #[test]
    fn a_refused_request_says_so() {
        assert_eq!(refused("http 403"), Some("Not allowed"));
        assert_eq!(refused("approved: fine"), None);
    }
}
