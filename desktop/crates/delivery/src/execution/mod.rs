//! One execution: its steps on a line, the step that needs somebody open, and the log.

mod dialogs;
mod events;
mod failure;
mod log;
mod timeline;

use std::collections::HashSet;
use std::sync::Arc;

use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Subscription, Window, div,
};
use sdi_client::models::{Approval, Execution, ExecutionStatus, Identity, humanize};
use sdi_ui::parts::{
    Facts, Frame, Off as _, Page, Shape, button, link, mono, note, open_url, primary, region, tabs, tip,
};
use sdi_ui::theme::dp;
use sdi_ui::{Family, Fetch, ProjectTab, Query, Route, Work, Working, needs, words};

use crate::{approvals, states};
use events::Events;
use failure::FailurePanel;
use log::Log;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Tab {
    #[default]
    Steps,
    Log,
}

pub struct ExecutionView {
    execution: Entity<Query<Execution>>,
    approvals: Entity<Query<Vec<Approval>>>,
    identities: Entity<Query<Vec<Identity>>>,
    events: Entity<Events>,
    tab: Tab,
    log: Log,
    /// Steps somebody opened or closed against what they do by themselves.
    turned: HashSet<String>,
    /// Steps whose details somebody asked for beside what is urgent about them.
    detailed: HashSet<String>,
    /// How to go on after the failure that is there now.
    failure: Option<Entity<FailurePanel>>,
    work: Work,
    _subscriptions: Vec<Subscription>,
}

impl Working for ExecutionView {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

/// Names of what an execution leaves behind, the most useful first.
const OUTPUTS: [(&str, &str); 4] = [
    ("pull_request_url", "Pull request"),
    ("container_url", "Container"),
    ("image", "Image"),
    ("workdir", "Working folder"),
];

/// The outputs with their names: those that are known, then the rest by name.
fn outputs(execution: &Execution) -> Vec<(String, &str)> {
    let known = OUTPUTS.iter().filter_map(|(key, name)| {
        execution
            .outputs
            .get(*key)
            .map(|value| ((*name).to_owned(), value.as_str()))
    });
    let is_known = |key: &str| OUTPUTS.iter().any(|(known, _)| *known == key);
    let rest = execution
        .outputs
        .iter()
        .filter(|(key, _)| !is_known(key))
        .map(|(key, value)| (humanize(key), value.as_str()));
    known.chain(rest).filter(|(_, value)| !value.is_empty()).collect()
}

fn is_url(value: &str) -> bool {
    value.starts_with("https://") || value.starts_with("http://")
}

impl ExecutionView {
    pub fn new(id: SharedString, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let of = id.to_string();
        let execution = Query::new(
            Fetch::new(format!("execution/{id}"), move |api| api.get_execution(&of))
                .on([Family::Executions, Family::Approvals]),
            cx,
        );
        let approvals = Query::new(approvals::waiting(), cx);
        let identities = Query::new(Fetch::new("identities", |api| api.list_identities()), cx);
        let events = cx.new(|cx| Events::new(id, cx));
        let subscriptions = vec![
            cx.observe_in(&execution, window, |this, _, window, cx| {
                this.follow_failure(window, cx);
                cx.notify();
            }),
            cx.observe(&approvals, |_, _, cx| cx.notify()),
            cx.observe(&identities, |_, _, cx| cx.notify()),
            cx.observe(&events, |_, _, cx| cx.notify()),
            cx.subscribe(&events, |this, events, grown, cx| {
                this.log.grow(&events.read(cx).list, *grown);
                cx.notify();
            }),
        ];
        let mut this = Self {
            execution,
            approvals,
            identities,
            events,
            tab: Tab::default(),
            log: Log::new(),
            turned: HashSet::new(),
            detailed: HashSet::new(),
            failure: None,
            work: Work::default(),
            _subscriptions: subscriptions,
        };
        // Both can be known already, from the last time the page was open.
        this.log.reset(&this.events.read(cx).list);
        this.follow_failure(window, cx);
        this
    }

    /// Keeps what was chosen and written for a failure as long as it is the same failure.
    fn follow_failure(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(execution) = self.execution.read(cx).value().cloned() else {
            return;
        };
        let failure = execution
            .failure
            .as_ref()
            .filter(|_| states::is_paused(execution.status));
        let known = self.failure.as_ref().map(|panel| &panel.read(cx).failure);
        if failure == known {
            return;
        }
        self.failure = failure.map(|failure| cx.new(|cx| FailurePanel::new(&execution, failure, window, cx)));
    }

    fn facts(&self, execution: &Execution, cx: &App) -> Vec<AnyElement> {
        let words = |text: String| div().child(text).into_any_element();
        let mut facts = vec![
            link(
                Route::project(execution.project_id.clone(), ProjectTab::Executions),
                execution.project_name.clone(),
                cx,
            ),
            words(states::runtime(&execution.adapter)),
        ];
        // Whose rights the steps have.
        if let Some(identities) = self.identities.read(cx).value() {
            let identity = identities.iter().find(|i| i.id == execution.identity_id);
            facts.push(match identity {
                Some(identity) => {
                    use gpui::{InteractiveElement as _, StatefulInteractiveElement as _};
                    let grants: Vec<&str> = identity.grants.iter().map(|g| g.permission.as_str()).collect();
                    let grants = format!("May do: {}", grants.join(", "));
                    div()
                        .id("identity")
                        .child(format!("Runs as {}", identity.name))
                        .tooltip(tip(grants))
                        .into_any_element()
                }
                None => words("Runs as an identity that no longer exists".into()),
            });
        }
        if let Some(proposal) = &execution.proposal_id {
            facts.push(link(Route::proposal(proposal.clone()), "From a proposal", cx));
        }
        if execution.revision > 1 {
            facts.push(words(format!("Plan {}", words::number(execution.revision))));
        }
        match execution.started_at {
            Some(from) => {
                facts.push(words(format!("Started {}", words::ago(from))));
                if let Some(to) = execution.finished_at {
                    facts.push(words(format!("Took {}", words::took(from, Some(to)))));
                }
            }
            None => facts.push(words(format!("Created {}", words::ago(execution.created_at)))),
        }
        facts
    }

    fn actions(&self, execution: &Arc<Execution>, cx: &App) -> Vec<AnyElement> {
        let mut actions = Vec::new();
        let off = needs(states::role_for(&execution.adapter), cx);
        // After a failure the choice stands beside the step, with stopping as one of its ways.
        if !states::is_over(execution.status) && self.failure.is_none() {
            let execution = execution.clone();
            actions.push(
                button("cancel", "Cancel")
                    .on_click(move |_, window, cx| {
                        dialogs::ask_to_cancel(&execution, false, window, cx);
                    })
                    .off(off.clone()),
            );
        }
        if execution.status == ExecutionStatus::Planning {
            let execution = execution.clone();
            actions.push(
                primary("start", "Start")
                    .on_click(move |_, window, cx| {
                        dialogs::ask_to_start(Execution::clone(&execution), window, cx);
                    })
                    .off(off),
            );
        }
        actions
    }

    fn result(&self, execution: &Execution, cx: &App) -> Option<AnyElement> {
        let outputs = outputs(execution);
        if outputs.is_empty() {
            return None;
        }
        let facts = outputs
            .into_iter()
            .fold(Facts::new().label_width(dp(120.)), |facts, (name, value)| {
                let value = if is_url(value) {
                    open_url(value.to_owned(), value.to_owned(), cx)
                } else {
                    mono(value.to_owned(), cx).into_any_element()
                };
                facts.fact(name, value)
            });
        Some(Frame::new("Result").child(facts).into_any_element())
    }

    fn steps(&self, execution: &Execution, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut frames: Vec<AnyElement> = self.result(execution, cx).into_iter().collect();
        if execution.steps.is_empty() {
            frames.push(note(sdi_ui::parts::Tone::Quiet, "This plan has no steps.", None, cx));
        } else {
            frames.push(self.timeline(execution, cx));
        }
        frames
    }
}

impl Render for ExecutionView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let query = self.execution.clone();
        let Some(execution) = query.read(cx).value().cloned() else {
            let waiting = region(&query, Shape::Rows(6), cx, |_, _| div().into_any_element());
            return Page::new("Execution").child(waiting);
        };
        let view = cx.entity().downgrade();
        let lines = self.events.read(cx).list.len() as i64;
        let tabs = tabs(
            "execution",
            [
                ("Steps", Some(execution.steps.len() as i64)),
                ("Log", (lines > 0).then_some(lines)),
            ],
            usize::from(self.tab == Tab::Log),
            move |ix, _, cx| {
                view.update(cx, |this, cx| {
                    this.tab = if ix == 0 { Tab::Steps } else { Tab::Log };
                    cx.notify();
                })
                .ok();
            },
            cx,
        );
        let page = Page::new(format!("#{}", execution.number))
            .heading(execution.title.clone())
            .lead(states::execution(execution.status))
            .facts(self.facts(&execution, cx))
            .actions(self.actions(&execution, cx))
            .tabs(tabs);
        match self.tab {
            Tab::Steps => page.children(self.steps(&execution, cx)),
            Tab::Log => page.fill().child(self.log(&execution, cx)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_outputs_come_first_and_empty_ones_not_at_all() {
        let outputs_of = |pairs: &[(&str, &str)]| {
            let execution = Execution {
                outputs: pairs.iter().map(|(k, v)| ((*k).into(), (*v).into())).collect(),
                ..Default::default()
            };
            let named = outputs(&execution);
            named.into_iter().map(|(name, _)| name).collect::<Vec<_>>()
        };
        let all = [
            ("a_digest", "x"),
            ("image", "web:1"),
            ("pull_request_url", "https://…"),
            ("workdir", ""),
        ];
        assert_eq!(outputs_of(&all), ["Pull request", "Image", "A digest"]);
        assert!(is_url("https://github.com") && !is_url("web:1"));
    }
}
