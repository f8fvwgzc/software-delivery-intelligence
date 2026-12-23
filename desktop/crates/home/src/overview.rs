//! Home: what needs you, and what went on lately.

use std::sync::Arc;

use chrono::{DateTime, Utc};
use gpui::{AnyElement, Context, Entity, IntoElement, ParentElement as _, Render, SharedString, Styled as _, Window};
use gpui_component::h_flex;
use sdi_client::models::{Approval, ApprovalStatus, Execution, Project, Proposal, ServiceStatus, SystemStatus};
use sdi_client::{ListApprovalsQuery, ListExecutionsQuery, ListProposalsQuery};
use sdi_ui::parts::{
    Frame, ListRow, Page, Shape, Tone, button, cell, dot, empty, failure, more_rows, note, placeholder, primary,
    region, skeleton,
};
use sdi_ui::theme::{self, palette};
use sdi_ui::{Family, Fetch, Query, Route, go, icons, status};

use crate::queue::{self, Kind, Task};

/// Tasks shown before "Show all".
const TASKS: usize = 8;
/// Executions and proposals together.
const RECENT: usize = 10;

pub struct OverviewView {
    projects: Entity<Query<Vec<Project>>>,
    approvals: Entity<Query<Vec<Approval>>>,
    executions: Entity<Query<Vec<Execution>>>,
    proposals: Entity<Query<Vec<Proposal>>>,
    system: Entity<Query<SystemStatus>>,
    all_tasks: bool,
}

/// An execution or a proposal, for one list of both.
enum Recent {
    Run(Execution),
    Proposal(Proposal),
}

impl Recent {
    fn at(&self) -> DateTime<Utc> {
        match self {
            Self::Run(run) => run.updated_at,
            Self::Proposal(proposal) => proposal.updated_at,
        }
    }
}

/// Both lists as one, newest first.
fn merged(runs: &[Execution], proposals: &[Proposal]) -> Vec<Recent> {
    let mut all: Vec<Recent> = runs
        .iter()
        .cloned()
        .map(Recent::Run)
        .chain(proposals.iter().cloned().map(Recent::Proposal))
        .collect();
    all.sort_by_key(|recent| std::cmp::Reverse(recent.at()));
    all.truncate(RECENT);
    all
}

impl OverviewView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let pending = ListApprovalsQuery {
            status: Some(ApprovalStatus::Pending),
            ..Default::default()
        };
        let projects = Query::new(
            Fetch::new("projects", |api| api.list_projects()).on([Family::Projects]),
            cx,
        );
        let approvals = Query::new(
            Fetch::new("approvals/pending", move |api| api.list_approvals(&pending)).on([Family::Approvals]),
            cx,
        );
        let executions = Query::new(
            Fetch::new("executions", |api| api.list_executions(&ListExecutionsQuery::default()))
                .on([Family::Executions]),
            cx,
        );
        let proposals = Query::new(
            Fetch::new("proposals", |api| api.list_proposals(&ListProposalsQuery::default())).on([Family::Proposals]),
            cx,
        );
        let system = Query::new(Fetch::new("system", |api| api.system_status()), cx);
        cx.observe(&projects, |_, _, cx| cx.notify()).detach();
        cx.observe(&approvals, |_, _, cx| cx.notify()).detach();
        cx.observe(&executions, |_, _, cx| cx.notify()).detach();
        cx.observe(&proposals, |_, _, cx| cx.notify()).detach();
        cx.observe(&system, |_, _, cx| cx.notify()).detach();
        Self {
            projects,
            approvals,
            executions,
            proposals,
            system,
            all_tasks: false,
        }
    }

    /// Said only when something is wrong: a healthy server is not news.
    fn trouble(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let system = self.system.read(cx).value()?.clone();
        let down: Vec<&str> = system
            .services
            .iter()
            .filter(|service| service.status != ServiceStatus::Serving)
            .map(|service| service.name.as_str())
            .collect();
        if down.is_empty() {
            return None;
        }
        let words = format!("Not answering: {}. Some pages stay empty until then.", down.join(", "));
        let look = button("system", "Look").on_click(|_, _, cx| go(Route::System, cx));
        Some(note(Tone::Warn, words, Some(look.into_any_element()), cx))
    }

    fn needs_you(&self, cx: &mut Context<Self>) -> Frame {
        let frame = Frame::new("Needs you").flush();
        // The three lists make one: none of them alone may say that nothing waits.
        let (projects, approvals, executions) = (
            self.projects.read(cx).value().cloned(),
            self.approvals.read(cx).value().cloned(),
            self.executions.read(cx).value().cloned(),
        );
        let (Some(projects), Some(approvals), Some(executions)) = (projects, approvals, executions) else {
            let errors = [
                self.projects.read(cx).error(),
                self.approvals.read(cx).error(),
                self.executions.read(cx).error(),
            ];
            let error = errors.into_iter().flatten().next().cloned();
            return frame.child(match error {
                Some(error) => failure(&error, None, cx),
                None => skeleton(Shape::Rows(3)),
            });
        };
        let tasks = queue::tasks(&projects, &approvals, &executions);
        if tasks.is_empty() {
            let text = "Approvals, failed steps and open questions show up here when they need somebody.";
            return frame.child(empty(icons::ok(), "Nothing waits for you", text, None, cx));
        }
        let shown = if self.all_tasks { tasks.len() } else { TASKS };
        let rows: Vec<ListRow> = tasks.iter().take(shown).map(|task| task_row(task, cx)).collect();
        let rest = tasks.len().saturating_sub(shown);
        let more = (rest > 0).then(|| {
            let all = cx.listener(|this, _, _, cx| {
                this.all_tasks = true;
                cx.notify();
            });
            more_rows("all-tasks", format!("Show {rest} more"), all, cx)
        });
        frame
            .count(tasks.len() as i64)
            .child(ListRow::list(rows))
            .children(more)
    }

    fn recent(&self, cx: &mut Context<Self>) -> AnyElement {
        let names = self.projects.read(cx).value().cloned();
        let proposals = self.proposals.read(cx).value().cloned();
        region(&self.executions, Shape::Rows(6), cx, |runs, cx| {
            let empty_list = Arc::default();
            let recent = merged(runs, proposals.as_ref().unwrap_or(&empty_list));
            if recent.is_empty() {
                let text = "Open a project and ask for a proposal. What comes of it is listed here.";
                return empty(icons::history(), "Nothing happened yet", text, None, cx);
            }
            let project = |id: &str| {
                let known = names.as_ref()?.iter().find(|project| project.id == id)?;
                Some(known.name.clone())
            };
            ListRow::list(recent.into_iter().map(|recent| match recent {
                Recent::Run(run) => row(
                    format!("run-{}", run.id),
                    format!("#{} {}", run.number, run.title),
                    run.project_name,
                    status::execution(run.status),
                    run.updated_at,
                    Route::execution(run.id),
                    cx,
                ),
                Recent::Proposal(proposal) => row(
                    format!("proposal-{}", proposal.id),
                    proposal.title.clone(),
                    project(&proposal.project_id).unwrap_or_default(),
                    status::proposal(proposal.status),
                    proposal.updated_at,
                    Route::proposal(proposal.id),
                    cx,
                ),
            }))
        })
    }
}

fn row(
    id: String,
    title: String,
    project: String,
    state: impl IntoElement,
    at: DateTime<Utc>,
    to: Route,
    cx: &Context<OverviewView>,
) -> ListRow {
    let line = h_flex()
        .min_w_0()
        .gap(theme::SM)
        .child(gpui::div().min_w_0().truncate().child(title))
        .child(
            gpui::div()
                .flex_none()
                .text_size(theme::CAPTION)
                .text_color(palette(cx).dim)
                .child(project),
        );
    ListRow::with(SharedString::from(id), line)
        .trail(state)
        .trail(h_flex().w(theme::dp(76.)).justify_end().child(cell::ago(at, cx)))
        .to(to)
}

fn task_row(task: &Task, cx: &Context<OverviewView>) -> ListRow {
    let tone = match task.kind {
        Kind::Paused | Kind::ScanFailed => Tone::Bad,
        Kind::Approval => Tone::Warn,
        Kind::Question => Tone::Quiet,
    };
    let mark = dot(
        SharedString::from(format!("dot-{}", task.id)),
        tone,
        false,
        &palette(cx),
    );
    let mut row = ListRow::new(SharedString::from(task.id.clone()), task.todo.clone())
        .lead(mark)
        .meta(task.project.clone())
        .detail(task.about.clone())
        .to(task.to.clone());
    if let Some(since) = task.since {
        row = row.trail(cell::ago(since, cx));
    }
    row
}

impl Render for OverviewView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = Page::new("Home");
        if self
            .projects
            .read(cx)
            .value()
            .is_some_and(|projects| projects.is_empty())
        {
            let text = "SDI reads a repository, tells you what it found, and proposes the next step with evidence. \
                        It changes nothing without your approval.";
            let connect = primary("connect", "Connect a repository").on_click(|_, _, cx| go(Route::Connect, cx));
            return page.fill().child(placeholder(empty(
                icons::connect(),
                "Connect your first repository",
                text,
                Some(connect.into_any_element()),
                cx,
            )));
        }
        page.children(self.trouble(cx))
            .child(self.needs_you(cx))
            .child(Frame::new("Recent").flush().child(self.recent(cx)))
    }
}

#[cfg(test)]
mod tests {
    use chrono::TimeDelta;

    use super::*;

    #[test]
    fn one_list_of_both_newest_first_and_not_too_long() {
        let now = Utc::now();
        let runs: Vec<Execution> = (0..8)
            .map(|n| Execution {
                updated_at: now - TimeDelta::hours(2 * n),
                ..Default::default()
            })
            .collect();
        let proposals: Vec<Proposal> = (0..8)
            .map(|n| Proposal {
                updated_at: now - TimeDelta::hours(2 * n + 1),
                ..Default::default()
            })
            .collect();
        let all = merged(&runs, &proposals);
        assert_eq!(all.len(), RECENT);
        assert!(all.windows(2).all(|pair| pair[0].at() >= pair[1].at()));
        assert!(matches!(all[1], Recent::Proposal(_)));
    }
}
