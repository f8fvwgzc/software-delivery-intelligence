//! Decisions: what was decided and why, by how far it reaches. Proposals are ranked by them.

mod form;
mod sheet;

use std::collections::HashSet;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Window, div,
};
use gpui_component::v_flex;
use sdi_client::ListDecisionsQuery;
use sdi_client::models::{Decision, DecisionScope, DecisionStatus, Project, Role};
use sdi_ui::parts::{
    ListRow, Off as _, Page, Shape, Width, cell, empty, more_rows, open_dialog, primary, region, section, segmented,
    stack,
};
use sdi_ui::theme::{dp, palette};
use sdi_ui::{Family, Fetch, Query, icons, needs, words};

pub use sheet::open;

use crate::projects;

/// Decisions of a group that are shown at first.
const FIRST: usize = 6;

/// Decisions of the workspace, with those that were replaced or only those in force.
fn fetch(replaced: bool) -> Fetch<Vec<Decision>> {
    let query = ListDecisionsQuery {
        project_id: None,
        include_superseded: replaced.then_some(true),
    };
    Fetch::new(format!("decisions/{replaced}"), move |api| api.list_decisions(&query)).on([Family::Decisions])
}

/// How far a decision reaches, in words.
fn reach(scope: DecisionScope) -> &'static str {
    match scope {
        DecisionScope::Organization => "The whole organization",
        DecisionScope::Department => "Departments",
        DecisionScope::Team => "Teams",
        _ => "One project",
    }
}

/// Groups from the widest reach to single projects, which stand in order of their names; each with
/// the newest decision first. `name` knows projects.
fn grouped(decisions: &[Decision], name: impl Fn(&str) -> Option<String>) -> Vec<(String, Vec<Decision>)> {
    let place = |d: &Decision| match d.scope {
        DecisionScope::Organization => (0, String::new()),
        DecisionScope::Department => (1, String::new()),
        DecisionScope::Team => (2, String::new()),
        _ => match d.project_id.as_deref().and_then(&name) {
            Some(project) => (3, project),
            None => (4, String::new()),
        },
    };
    let mut sorted: Vec<_> = decisions.iter().map(|d| (place(d), d.clone())).collect();
    sorted.sort_by(|(a, x), (b, y)| {
        let names = a.0.cmp(&b.0).then_with(|| a.1.to_lowercase().cmp(&b.1.to_lowercase()));
        names.then_with(|| y.created_at.cmp(&x.created_at))
    });
    let mut groups: Vec<((i32, String), Vec<Decision>)> = Vec::new();
    for (key, decision) in sorted {
        match groups.last_mut() {
            Some((last, of)) if *last == key => of.push(decision),
            _ => groups.push((key, vec![decision])),
        }
    }
    let title = |(rank, project): (i32, String), scope: DecisionScope| match rank {
        3 => project,
        4 => "Projects that are gone".into(),
        _ => reach(scope).into(),
    };
    groups
        .into_iter()
        .map(|(key, of)| {
            let scope = of.first().map(|d| d.scope).unwrap_or_default();
            (title(key, scope), of)
        })
        .collect()
}

pub struct DecisionsView {
    decisions: Entity<Query<Vec<Decision>>>,
    projects: Entity<Query<Vec<Project>>>,
    /// Whether decisions that no longer hold are listed too.
    replaced: bool,
    /// Groups that are shown whole.
    whole: HashSet<String>,
}

impl DecisionsView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let decisions = Query::new(fetch(false), cx);
        let projects = Query::new(projects(), cx);
        cx.observe(&decisions, |_, _, cx| cx.notify()).detach();
        cx.observe(&projects, |_, _, cx| cx.notify()).detach();
        cx.observe(&sdi_ui::app(cx), |_, _, cx| cx.notify()).detach();
        Self {
            decisions,
            projects,
            replaced: false,
            whole: HashSet::new(),
        }
    }

    fn row(decision: &Decision, cx: &mut Context<Self>) -> ListRow {
        let holds = decision.status != DecisionStatus::Superseded;
        let why = match decision.reasons.len() {
            0 => None,
            n => Some(words::counted(n as i64, "reason")),
        };
        let id = decision.id.clone();
        let title = div()
            .truncate()
            .when(!holds, |s| s.text_color(palette(cx).dim))
            .child(decision.title.clone());
        let mut row = ListRow::with(SharedString::from(format!("decision-{id}")), title);
        if !decision.statement.is_empty() {
            row = row.detail(decision.statement.clone());
        } else if let Some(why) = &why {
            row = row.meta(why.clone());
        }
        if !holds {
            row = row.trail("no longer holds");
        } else if let Some(why) = why.filter(|_| !decision.statement.is_empty()) {
            row = row.trail(why);
        }
        row.trail(cell::ago(decision.created_at, cx))
            .on_click(move |_, window, cx| open(&id, window, cx))
    }

    fn list(&self, all: &[Decision], cx: &mut Context<Self>) -> AnyElement {
        let projects = self.projects.read(cx).value().cloned();
        let name = |id: &str| {
            let projects = projects.as_ref()?;
            projects.iter().find(|p| p.id == id).map(|p| p.name.clone())
        };
        let groups = grouped(all, name).into_iter().enumerate().map(|(ix, (title, of))| {
            let shown = if self.whole.contains(&title) { of.len() } else { FIRST };
            let rows: Vec<ListRow> = of.iter().take(shown).map(|d| Self::row(d, cx)).collect();
            let more = (of.len() > shown).then(|| {
                let title = title.clone();
                let show = cx.listener(move |this, _, _, cx| {
                    this.whole.insert(title.clone());
                    cx.notify();
                });
                more_rows("more", format!("Show {} more", of.len() - shown), show, cx)
            });
            v_flex()
                .id(("decisions", ix))
                .child(section(title, Some(of.len() as i64), cx))
                .child(ListRow::list(rows))
                .children(more)
                .into_any_element()
        });
        stack(groups.collect::<Vec<_>>()).into_any_element()
    }
}

impl Render for DecisionsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let which = segmented(
            "decisions-which",
            ["In force", "All"],
            usize::from(self.replaced),
            move |ix, _, cx| {
                view.update(cx, |this, cx| {
                    this.replaced = ix == 1;
                    let fetch = fetch(this.replaced);
                    this.decisions.update(cx, |query, cx| query.ask(fetch, cx));
                    cx.notify();
                });
            },
        );
        let record = {
            let (decisions, projects) = (self.decisions.clone(), self.projects.clone());
            primary("record", "Record a decision")
                .on_click(move |_, window, cx| {
                    let (decisions, projects) = (decisions.clone(), projects.clone());
                    let view = cx.new(|cx| form::DecisionForm::new(decisions, projects, window, cx));
                    open_dialog("Record a decision", dp(480.), view, window, cx);
                })
                .off(needs(Role::Member, cx))
        };
        let list = region(&self.decisions, Shape::Rows(8), cx, |all, cx| {
            if all.is_empty() {
                return empty(
                    icons::decisions(),
                    "No decisions yet",
                    "They are recorded when somebody accepts a proposal, answers a question, or writes one down here.",
                    None,
                    cx,
                );
            }
            self.list(all, cx)
        });
        Page::new("Decisions")
            .width(Width::Reading)
            .action(which)
            .action(record)
            .child(list)
    }
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, Utc};

    use super::*;

    fn decision(title: &str, scope: DecisionScope, project: Option<&str>, day: u32) -> Decision {
        let at: DateTime<Utc> = format!("2026-12-{day:02}T08:00:00Z").parse().unwrap();
        Decision {
            title: title.into(),
            scope,
            project_id: project.map(Into::into),
            created_at: at,
            ..Default::default()
        }
    }

    #[test]
    fn the_widest_reach_stands_first_then_projects_by_name() {
        use DecisionScope::{Organization, Project, Team};
        let all = [
            decision("web old", Project, Some("p1"), 1),
            decision("team", Team, Some("p1"), 2),
            decision("ledger", Project, Some("p3"), 3),
            decision("web new", Project, Some("p1"), 4),
            decision("lost", Project, Some("gone"), 5),
            decision("all", Organization, None, 6),
        ];
        let name = |id: &str| match id {
            "p1" => Some("web".to_owned()),
            "p3" => Some("Ledger".to_owned()),
            _ => None,
        };
        let groups: Vec<(String, Vec<String>)> = grouped(&all, name)
            .into_iter()
            .map(|(title, of)| (title, of.into_iter().map(|d| d.title).collect()))
            .collect();
        let titles: Vec<&str> = groups.iter().map(|(title, _)| title.as_str()).collect();
        assert_eq!(
            titles,
            [
                "The whole organization",
                "Teams",
                "Ledger",
                "web",
                "Projects that are gone"
            ]
        );
        assert_eq!(groups[3].1, ["web new", "web old"]);
    }
}
