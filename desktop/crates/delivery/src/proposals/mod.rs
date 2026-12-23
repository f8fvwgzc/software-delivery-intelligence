//! Proposals: what waits for a decision first, then what was decided. Of all projects or of one.

pub mod generate;

use std::collections::HashMap;

use gpui::{AnyElement, AppContext as _, Context, Entity, IntoElement, Render, SharedString, Subscription, Window};
use sdi_client::ListProposalsQuery;
use sdi_client::models::{Project, Proposal, ProposalKind, ProposalOption, ProposalStatus, Role};
use sdi_ui::parts::{
    Col, Frame, ListRow, Off as _, Page, Pick, Table, TableRow, button, cell, dropdown, empty, more_rows, open_dialog,
    primary, region_of, stack,
};
use sdi_ui::theme::dp;
use sdi_ui::{Family, Fetch, Query, Route, icons, needs, words};

use crate::pages::{self, PAGE};
use crate::states;
use generate::Generate;

pub struct ProposalsView {
    project: Option<SharedString>,
    proposals: Entity<Query<Vec<Proposal>>>,
    projects: Entity<Query<Vec<Project>>>,
    rows: usize,
    kind: Option<ProposalKind>,
    _subscriptions: Vec<Subscription>,
}

/// The projects, for their names. The sidebar asks the same.
pub fn projects() -> Fetch<Vec<Project>> {
    Fetch::new("projects", |api| api.list_projects()).on([Family::Projects])
}

fn fetch(project: Option<&SharedString>, rows: usize) -> Fetch<Vec<Proposal>> {
    let project = project.map(|p| p.to_string());
    let scope = project.as_deref().unwrap_or("all");
    Fetch::new(format!("proposals/{scope}/{rows}"), move |api| {
        pages::newest(
            rows,
            |p: &Proposal| p.created_at,
            |before| {
                api.list_proposals(&ListProposalsQuery {
                    project_id: project.clone(),
                    limit: Some(PAGE as i64),
                    before,
                })
            },
        )
    })
    .on([Family::Proposals])
}

/// `$62 a month`, or that it costs nothing.
pub fn monthly(usd: f64) -> String {
    if usd <= 0. {
        "free".into()
    } else {
        format!("{} a month", words::dollars(usd))
    }
}

/// The option that was accepted, or the one that is recommended.
fn leading(proposal: &Proposal) -> Option<&ProposalOption> {
    let id = proposal
        .accepted_option_id
        .as_ref()
        .unwrap_or(&proposal.recommended_option_id);
    proposal.options.iter().find(|option| option.id == *id)
}

impl ProposalsView {
    pub fn new(project: Option<SharedString>, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let proposals = Query::new(fetch(project.as_ref(), PAGE), cx);
        let projects = Query::new(projects(), cx);
        let subscriptions = vec![
            cx.observe(&proposals, |_, _, cx| cx.notify()),
            cx.observe(&projects, |_, _, cx| cx.notify()),
        ];
        Self {
            project,
            proposals,
            projects,
            rows: PAGE,
            kind: None,
            _subscriptions: subscriptions,
        }
    }

    fn generate(&self, id: &'static str, cx: &mut Context<Self>) -> AnyElement {
        primary(id, "Generate a proposal")
            .on_click(cx.listener(|this, _, window, cx| {
                let project = this.project.clone();
                let view = cx.new(|cx| Generate::new(project, window, cx));
                open_dialog("Generate a proposal", dp(460.), view, window, cx);
            }))
            .off(needs(Role::Member, cx))
    }

    /// Filters by kind, offering the kinds there are.
    fn kinds(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let proposals = self.proposals.read(cx).value()?.clone();
        let there: Vec<ProposalKind> = states::proposal_kinds()
            .filter(|kind| Some(*kind) == self.kind || proposals.iter().any(|p| p.kind == *kind))
            .collect();
        if there.len() < 2 && self.kind.is_none() {
            return None;
        }
        let view = cx.entity().downgrade();
        let picks = std::iter::once(None)
            .chain(there.into_iter().map(Some))
            .map(|kind| {
                let view = view.clone();
                Pick::new(kind_label(kind), move |_, cx| {
                    view.update(cx, |this, cx| {
                        this.kind = kind;
                        cx.notify();
                    })
                    .ok();
                })
                .chosen(kind == self.kind)
            })
            .collect();
        Some(dropdown("kind", kind_label(self.kind), picks))
    }

    fn undecided(&self, proposals: &[&Proposal], names: &HashMap<&str, &str>, cx: &mut Context<Self>) -> AnyElement {
        if proposals.is_empty() {
            let text = "A proposal that was generated stays here until somebody accepts or rejects it.";
            return empty(icons::proposals(), "Nothing to decide", text, None, cx);
        }
        ListRow::list(proposals.iter().map(|p| {
            let mut row = ListRow::new(SharedString::from(format!("proposal-{}", p.id)), p.title.clone());
            if self.project.is_none() {
                row = row.meta(project_name(names, p));
            }
            row = row.meta(states::proposal_kind(p.kind));
            if let Some(option) = leading(p) {
                let cost = monthly(option.estimated_monthly_cost_usd);
                row = row.detail(format!("Recommends {}, {}", option.title, cost));
            }
            if p.status == ProposalStatus::Negotiating {
                row = row.trail(states::proposal(p.status));
            }
            row.trail(cell::ago(p.updated_at, cx)).to(Route::proposal(p.id.clone()))
        }))
    }

    fn decided(&self, proposals: &[&Proposal], names: &HashMap<&str, &str>, cx: &mut Context<Self>) -> AnyElement {
        let mut cols = vec![Col::flex("Proposal", 2.)];
        if self.project.is_none() {
            cols.push(Col::flex("Project", 0.8));
        }
        cols.extend([
            Col::fixed("Decision", 100.),
            Col::flex("Option", 1.6),
            Col::fixed("When", 90.).right(),
        ]);
        let rows = proposals.iter().map(|p| {
            let mut cells = vec![cell::name(p.title.clone())];
            if self.project.is_none() {
                cells.push(cell::dim(project_name(names, p), cx));
            }
            let accepted = p.accepted_option_id.as_ref().and(leading(p));
            cells.extend([
                states::proposal(p.status).into_any_element(),
                cell::dim(accepted.map_or(words::NONE.to_owned(), |o| o.title.clone()), cx),
                cell::ago(p.updated_at, cx),
            ]);
            TableRow::new(cells).to(Route::proposal(p.id.clone()))
        });
        Table::new("decided", cols).rows(rows).into_any_element()
    }

    fn lists(&self, all: &[Proposal], cx: &mut Context<Self>) -> AnyElement {
        let projects = self.projects.read(cx).value().cloned().unwrap_or_default();
        let names = projects.iter().map(|p| (p.id.as_str(), p.name.as_str())).collect();
        let (open, decided): (Vec<&Proposal>, Vec<&Proposal>) = all
            .iter()
            .filter(|p| self.kind.is_none_or(|kind| kind == p.kind))
            .partition(|p| states::is_open(p.status));
        let mut frames = vec![
            Frame::new("To decide")
                .count(open.len())
                .flush()
                .child(self.undecided(&open, &names, cx))
                .into_any_element(),
        ];
        let more = pages::has_more(all.len());
        if !decided.is_empty() || more {
            let mut frame = Frame::new("Decided").flush().child(self.decided(&decided, &names, cx));
            if more {
                frame = frame.child(more_rows(
                    "earlier",
                    "Show earlier proposals",
                    cx.listener(|this, _, _, cx| {
                        this.rows += PAGE;
                        let fetch = fetch(this.project.as_ref(), this.rows);
                        this.proposals.update(cx, |query, cx| query.ask(fetch, cx));
                    }),
                    cx,
                ));
            }
            frames.push(frame.into_any_element());
        }
        stack(frames).into_any_element()
    }
}

fn kind_label(kind: Option<ProposalKind>) -> String {
    kind.map_or("All kinds".into(), states::proposal_kind)
}

fn project_name(names: &HashMap<&str, &str>, proposal: &Proposal) -> String {
    names
        .get(proposal.project_id.as_str())
        .map_or(words::NONE, |name| *name)
        .to_owned()
}

impl Render for ProposalsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let nothing = self.proposals.read(cx).value().is_some_and(|all| all.is_empty());
        let list = region_of(
            &self.proposals,
            6,
            |cx| {
                let text = "Say what you need, and SDI ranks the ways to get there for your repository: with their \
                            cost, a plan and the files.";
                let action = self.generate("generate-first", cx);
                empty(icons::proposals(), "No proposals yet", text, Some(action), cx)
            },
            cx,
            |all, cx| self.lists(all, cx),
        );
        let mut page = Page::new("Proposals").subtitle("What SDI recommends, and what became of it");
        // An empty page has the button where one looks.
        if !nothing {
            page = page.actions(self.kinds(cx)).action(self.generate("generate", cx));
        }
        page.child(list)
    }
}

/// A plain button that leads to the place where proposals of a project are made.
pub fn generate_again(project: String, cx: &mut gpui::App) -> AnyElement {
    button("again", "Generate a new one")
        .on_click(move |_, window, cx| {
            let project = Some(project.clone().into());
            let view = cx.new(|cx| Generate::new(project, window, cx));
            open_dialog("Generate a proposal", dp(460.), view, window, cx);
        })
        .off(needs(Role::Member, cx))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_accepted_option_leads_before_the_recommended_one() {
        let option = |id: &str| ProposalOption {
            id: id.into(),
            ..Default::default()
        };
        let mut proposal = Proposal {
            options: vec![option("a"), option("b")],
            recommended_option_id: "a".into(),
            ..Default::default()
        };
        assert_eq!(leading(&proposal).map(|o| o.id.as_str()), Some("a"));
        proposal.accepted_option_id = Some("b".into());
        assert_eq!(leading(&proposal).map(|o| o.id.as_str()), Some("b"));
        proposal.accepted_option_id = Some("gone".into());
        assert!(leading(&proposal).is_none());
    }

    #[test]
    fn nothing_to_pay_is_free() {
        assert_eq!(monthly(0.), "free");
        assert_eq!(monthly(62.), "$62 a month");
    }
}
