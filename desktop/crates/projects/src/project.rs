//! What every page of a project starts from: the project itself, how its last scan went, and answers
//! that only a new scan changes.

use std::sync::Arc;

use gpui::{AnyElement, App, Entity, IntoElement as _, SharedString};
use gpui_component::Icon;
use sdi_client::models::{Project, ProjectMode, ProjectStatus, Role};
use sdi_client::{Client, Result};
use sdi_ui::parts::{Status, Tone, button, empty};
use sdi_ui::{Family, Fetch, ProjectTab, Query, go, needs, words};

pub type Projects = Entity<Query<Vec<Project>>>;

/// Every project of the workspace. The sidebar shows the same answer, so a project's page has its
/// project at once and never disagrees with the menu beside it.
pub fn all(cx: &mut App) -> Projects {
    Query::new(
        Fetch::new("projects", |api| api.list_projects()).on([Family::Projects]),
        cx,
    )
}

pub fn find(projects: &Projects, id: &str, cx: &App) -> Option<Project> {
    projects.read(cx).value()?.iter().find(|p| p.id == id).cloned()
}

/// The repository's name; its whole name where the server knows no short one.
pub fn name(project: &Project) -> SharedString {
    let name = if project.name.is_empty() {
        &project.repo_full_name
    } else {
        &project.name
    };
    name.clone().into()
}

/// A scan is queued or running.
pub fn is_busy(project: &Project) -> bool {
    matches!(project.status, ProjectStatus::Pending | ProjectStatus::Scanning)
}

/// How the last scan stands, in a word. A project that is ready says when it was scanned instead.
pub fn scan_state(project: &Project) -> (&'static str, Tone) {
    match project.status {
        ProjectStatus::Pending => ("Scan queued", Tone::Quiet),
        ProjectStatus::Scanning => ("Scanning", Tone::Accent),
        ProjectStatus::Failed => ("Scan failed", Tone::Bad),
        ProjectStatus::Ready => ("Scanned", Tone::Good),
        _ => ("Unknown", Tone::Quiet),
    }
}

pub fn scan_status(project: &Project) -> Status {
    let (word, tone) = scan_state(project);
    Status::new(word, tone).busy(project.status == ProjectStatus::Scanning)
}

/// What a person has to do about a project, the most urgent first.
pub fn attention(project: &Project) -> Option<(SharedString, Tone)> {
    if project.status == ProjectStatus::Failed {
        return Some(("The scan failed".into(), Tone::Bad));
    }
    (project.open_questions > 0).then(|| (words::counted(project.open_questions, "question").into(), Tone::Warn))
}

/// Whether accepted plans may run. Everything that is not clearly "execute" only looks.
pub fn may_act(project: &Project) -> bool {
    project.mode == ProjectMode::Execute
}

/// Why no scan can be started now.
pub fn scan_off(project: &Project, cx: &App) -> Option<SharedString> {
    needs(Role::Member, cx).or_else(|| is_busy(project).then(|| "A scan is under way".into()))
}

/// The word for a maturity score (CONTRACT.md §13); the server's own word when it sent one.
pub fn stage(word: &str, score: i64) -> &'static str {
    match (word, score) {
        ("modern", _) => "Modern",
        ("transitional", _) => "Transitional",
        ("legacy", _) => "Legacy",
        (_, 70..) => "Modern",
        (_, 35..) => "Transitional",
        _ => "Legacy",
    }
}

/// What a page that lives on the scan shows before there was one. `what` is in the plural.
pub fn unscanned(id: &SharedString, icon: Icon, what: &str, cx: &App) -> AnyElement {
    let route = ProjectTab::Understanding.of(id.clone());
    let to = button("overview", "Go to the overview").on_click(move |_, _, cx| go(route.clone(), cx));
    let text = "The overview shows how the scan goes.";
    empty(
        icon,
        format!("{what} appear after the first scan"),
        text,
        Some(to.into_any_element()),
        cx,
    )
}

/// An answer that is made by a scan and stays until the next one. It is asked for when the project
/// is known, and again only when another scan has finished: a scan that is running tells of itself
/// many times, and none of those is news for these.
pub struct Scanned<T> {
    name: &'static str,
    call: Arc<dyn Fn(&Client, &str) -> Result<T> + Send + Sync>,
    query: Option<Entity<Query<T>>>,
}

impl<T: PartialEq + Send + Sync + 'static> Scanned<T> {
    /// `name` is the first part of the answer's key.
    pub fn new(name: &'static str, call: impl Fn(&Client, &str) -> Result<T> + Send + Sync + 'static) -> Self {
        Self {
            name,
            call: Arc::new(call),
            query: None,
        }
    }

    /// Asks when this scan of the project was not asked for before. The new query, when it is the
    /// first: the view observes it.
    pub fn follow(&mut self, project: &Project, cx: &mut App) -> Option<Entity<Query<T>>> {
        let (id, call) = (project.id.clone(), self.call.clone());
        let fetch = Fetch::new(key(self.name, project), move |api| call(api, &id));
        match &self.query {
            Some(query) => {
                query.update(cx, |query, cx| query.ask(fetch, cx));
                None
            }
            None => {
                let query = Query::new(fetch, cx);
                self.query = Some(query.clone());
                Some(query)
            }
        }
    }

    pub fn query(&self) -> Option<&Entity<Query<T>>> {
        self.query.as_ref()
    }

    pub fn value(&self, cx: &App) -> Option<Arc<T>> {
        self.query.as_ref()?.read(cx).value().cloned()
    }

    /// Asks again though no scan has finished: something else changed it.
    pub fn refetch(&self, cx: &mut App) {
        if let Some(query) = &self.query {
            query.update(cx, |query, cx| query.refetch(cx));
        }
    }
}

fn key(name: &str, project: &Project) -> String {
    let scan = project.last_scanned_at.map_or(0, |at| at.timestamp());
    format!("{name}/{}/{scan}", project.id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(status: ProjectStatus, open_questions: i64) -> Project {
        Project {
            id: "p1".into(),
            status,
            open_questions,
            ..Default::default()
        }
    }

    #[test]
    fn a_failed_scan_comes_before_questions() {
        let words = |p: &Project| attention(p).map(|(words, _)| words.to_string());
        assert_eq!(
            words(&project(ProjectStatus::Failed, 3)).as_deref(),
            Some("The scan failed")
        );
        assert_eq!(words(&project(ProjectStatus::Ready, 1)).as_deref(), Some("1 question"));
        assert_eq!(words(&project(ProjectStatus::Ready, 0)), None);
    }

    #[test]
    fn a_word_nobody_knows_does_not_let_plans_run() {
        let mut p = project(ProjectStatus::Ready, 0);
        for (mode, may) in [("execute", true), ("observe", false), ("assist", false)] {
            p.mode = ProjectMode::from(mode);
            assert_eq!(may_act(&p), may, "{mode}");
        }
    }

    #[test]
    fn the_key_changes_when_a_scan_finishes_and_not_while_it_runs() {
        let mut p = project(ProjectStatus::Ready, 0);
        let before = key("facts", &p);
        p.status = ProjectStatus::Scanning;
        assert_eq!(key("facts", &p), before);
        p.last_scanned_at = "2026-12-23T08:12:00Z".parse().ok();
        assert_ne!(key("facts", &p), before);
    }

    #[test]
    fn the_stage_follows_the_score_when_the_server_says_nothing() {
        assert_eq!(stage("", 72), "Modern");
        assert_eq!(stage("", 35), "Transitional");
        assert_eq!(stage("", 0), "Legacy");
        assert_eq!(stage("legacy", 90), "Legacy");
    }
}
