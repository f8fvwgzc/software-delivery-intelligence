//! What waits for a person, in the order it should be looked at.

use chrono::{DateTime, Utc};
use sdi_client::models::{Approval, ApprovalStatus, Execution, Project, ProjectStatus};
use sdi_ui::{ProjectTab, Route, status, words};

/// Why something waits, most pressing first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// A run stopped on a failure.
    Paused,
    Approval,
    /// The last scan failed, so what is known is old or nothing.
    ScanFailed,
    Question,
}

/// One thing somebody has to do.
#[derive(Debug, Clone, PartialEq)]
pub struct Task {
    pub id: String,
    pub kind: Kind,
    /// What to do, in a few words.
    pub todo: String,
    pub project: String,
    /// What it is about.
    pub about: String,
    pub since: Option<DateTime<Utc>>,
    pub to: Route,
}

/// Paused runs, approvals, failed scans, open questions; the oldest of each first.
pub fn tasks(projects: &[Project], approvals: &[Approval], executions: &[Execution]) -> Vec<Task> {
    let mut tasks: Vec<Task> = executions
        .iter()
        .filter(|run| status::is_paused(run.status))
        .map(paused)
        .chain(
            approvals
                .iter()
                .filter(|a| a.status == ApprovalStatus::Pending)
                .map(approval),
        )
        .chain(
            projects
                .iter()
                .filter(|p| p.status == ProjectStatus::Failed)
                .map(scan_failed),
        )
        .chain(projects.iter().filter(|p| p.open_questions > 0).map(questions))
        .collect();
    tasks.sort_by(|a, b| a.kind.cmp(&b.kind).then(a.since.cmp(&b.since)));
    tasks
}

fn paused(run: &Execution) -> Task {
    let failure = run.failure.as_ref();
    Task {
        id: format!("paused-{}", run.id),
        kind: Kind::Paused,
        todo: match failure {
            Some(failure) if !failure.options.is_empty() => "Choose how to go on after a failure".into(),
            Some(_) => "Say how to go on after a failure".into(),
            None => "A step failed and is being looked into".into(),
        },
        project: run.project_name.clone(),
        about: format!("#{} {}", run.number, run.title),
        since: Some(failure.map_or(run.updated_at, |failure| failure.occurred_at)),
        to: Route::execution(run.id.clone()),
    }
}

fn approval(approval: &Approval) -> Task {
    Task {
        id: format!("approval-{}", approval.id),
        kind: Kind::Approval,
        todo: format!("Approve “{}”", approval.step_title),
        project: approval.project_name.clone(),
        about: format!("#{} {}", approval.execution_number, approval.execution_title),
        since: Some(approval.requested_at),
        to: Route::Approvals,
    }
}

fn scan_failed(project: &Project) -> Task {
    Task {
        id: format!("scan-{}", project.id),
        kind: Kind::ScanFailed,
        todo: "Look at the scan that failed".into(),
        project: project.name.clone(),
        about: project.repo_full_name.clone(),
        since: project.last_scanned_at,
        to: ProjectTab::Understanding.of(project.id.clone()),
    }
}

fn questions(project: &Project) -> Task {
    Task {
        id: format!("questions-{}", project.id),
        kind: Kind::Question,
        todo: format!("Answer {}", words::counted(project.open_questions, "question")),
        project: project.name.clone(),
        about: project.repo_full_name.clone(),
        since: project.last_scanned_at,
        to: ProjectTab::Understanding.of(project.id.clone()),
    }
}

#[cfg(test)]
mod tests {
    use chrono::TimeDelta;
    use sdi_client::models::ExecutionStatus;

    use super::*;

    #[test]
    fn a_stopped_run_comes_before_approvals_and_the_oldest_first() {
        let now = Utc::now();
        let approval = |id: &str, hours: i64, status| Approval {
            id: id.into(),
            status,
            requested_at: now - TimeDelta::hours(hours),
            ..Default::default()
        };
        let approvals = [
            approval("new", 1, ApprovalStatus::Pending),
            approval("old", 9, ApprovalStatus::Pending),
            approval("decided", 20, ApprovalStatus::Approved),
        ];
        let run = |id: &str, status| Execution {
            id: id.into(),
            status,
            updated_at: now,
            ..Default::default()
        };
        let runs = [
            run("ok", ExecutionStatus::Succeeded),
            run("stuck", ExecutionStatus::Paused),
        ];
        let projects = [
            Project {
                id: "asks".into(),
                open_questions: 2,
                ..Default::default()
            },
            Project {
                id: "broken".into(),
                status: ProjectStatus::Failed,
                ..Default::default()
            },
        ];
        let ids: Vec<String> = tasks(&projects, &approvals, &runs).into_iter().map(|t| t.id).collect();
        assert_eq!(
            ids,
            [
                "paused-stuck",
                "approval-old",
                "approval-new",
                "scan-broken",
                "questions-asks"
            ]
        );
    }

    #[test]
    fn nothing_to_do_is_nothing() {
        assert!(tasks(&[Project::default()], &[], &[]).is_empty());
    }
}
