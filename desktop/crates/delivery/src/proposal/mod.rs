//! One proposal: the page where a person decides. The options beside each other, the one that is open
//! from close by, and the conversation that changes their order.

mod budget;
mod decide;
mod files;
mod option;
mod options;
mod talk;

use std::sync::Arc;
use std::time::Duration;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString, Styled as _,
    Subscription, Task, Window, div, relative,
};
use gpui_component::input::{InputEvent, TextareaState};
use gpui_component::v_flex;
use sdi_client::models::{Message, PlatformEvent, Project, Proposal, ProposalOption, ProposalStatus, Role};
use sdi_ui::parts::{
    Frame, Off as _, Page, Shape, Status, Tone, button, cell, columns, link, note, open_dialog, primary, region, stack,
};
use sdi_ui::state::Happened;
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{Family, Fetch, ProjectTab, Query, Route, Work, Working, app, needs, words};

use crate::proposals::{monthly, projects};
use crate::states;

/// How long "The files are ready" stays.
const READY: Duration = Duration::from_millis(2500);

/// What the server does for a proposal that was just asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Writing {
    Reading,
    Ranking,
    Files,
    Ready,
}

impl Writing {
    /// The step an event of the workspace tells of (CONTRACT.md §6, "Realtime").
    fn of(event: &PlatformEvent) -> Option<Self> {
        match (event.action.as_str(), event.data.get("step")?.as_str()) {
            ("progress", "retrieving_context") => Some(Self::Reading),
            ("progress", "ranking") => Some(Self::Ranking),
            ("progress", "generating_artifacts") => Some(Self::Files),
            ("updated", "done") => Some(Self::Ready),
            _ => None,
        }
    }

    fn status(self) -> Status {
        match self {
            Self::Reading => Status::new("Reading the project", Tone::Accent).busy(true),
            Self::Ranking => Status::new("Ranking the options", Tone::Accent).busy(true),
            Self::Files => Status::new("Writing the files", Tone::Accent).busy(true),
            Self::Ready => Status::new("The files are ready", Tone::Good),
        }
    }
}

pub struct ProposalView {
    id: SharedString,
    proposal: Entity<Query<Proposal>>,
    messages: Entity<Query<Vec<Message>>>,
    projects: Entity<Query<Vec<Project>>>,
    /// The option that was clicked; without one the page follows the recommendation, also when a
    /// message changes it.
    chosen: Option<SharedString>,
    tab: option::Tab,
    files: Option<files::Files>,
    draft: Entity<TextareaState>,
    /// A message that is being answered.
    sending: Option<SharedString>,
    /// Why the last message was not answered.
    refused: Option<SharedString>,
    all_messages: bool,
    writing: Option<Writing>,
    work: Work,
    _ready: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl Working for ProposalView {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

/// The option that is open: the accepted one, the one that was clicked, the recommended one.
fn focus<'a>(proposal: &'a Proposal, chosen: Option<&str>) -> Option<&'a ProposalOption> {
    let find = |id: &str| proposal.options.iter().find(|option| option.id == id);
    chosen
        .and_then(find)
        .or_else(|| proposal.accepted_option_id.as_deref().and_then(find))
        .or_else(|| find(&proposal.recommended_option_id))
        .or_else(|| options::ranked(proposal).first().copied())
}

impl ProposalView {
    pub fn new(id: SharedString, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (of, its) = (id.to_string(), id.to_string());
        let proposal = Query::new(
            Fetch::new(format!("proposal/{id}"), move |api| api.get_proposal(&of)).on([Family::Proposals]),
            cx,
        );
        let messages = Query::new(
            Fetch::new(format!("proposal/{id}/messages"), move |api| api.list_messages(&its)).on([Family::Proposals]),
            cx,
        );
        let projects = Query::new(projects(), cx);
        let draft = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(3)
                .submit_on_enter(true)
                .placeholder("What should change?")
        });
        let subscriptions = vec![
            cx.observe(&proposal, |this, _, cx| {
                this.follow_files(cx);
                cx.notify();
            }),
            cx.observe(&messages, |_, _, cx| cx.notify()),
            cx.observe(&projects, |_, _, cx| cx.notify()),
            cx.observe(&draft, |_, _, cx| cx.notify()),
            cx.subscribe_in(&draft, window, |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { shift: false, .. }) {
                    this.send(window, cx);
                }
            }),
            cx.subscribe(&app(cx), |this, _, event: &Happened, cx| this.happened(&event.0, cx)),
        ];
        Self {
            id,
            proposal,
            messages,
            projects,
            chosen: None,
            tab: option::Tab::default(),
            files: None,
            draft,
            sending: None,
            refused: None,
            all_messages: false,
            writing: None,
            work: Work::default(),
            _ready: None,
            _subscriptions: subscriptions,
        }
    }

    /// Follows the writing of the proposal: its options are there at once, its files later.
    fn happened(&mut self, event: &PlatformEvent, cx: &mut Context<Self>) {
        if event.entity != "proposal" || event.entity_id != self.id.as_ref() {
            return;
        }
        let Some(step) = Writing::of(event) else { return };
        self.writing = Some(step);
        self._ready = (step == Writing::Ready).then(|| {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(READY).await;
                this.update(cx, |this, cx| {
                    this.writing = None;
                    cx.notify();
                })
                .ok();
            })
        });
        cx.notify();
    }

    /// Somebody decided in a dialog of this page.
    fn decided(&mut self, proposal: Proposal, cx: &mut Context<Self>) {
        self.chosen = None;
        self.proposal.update(cx, |query, cx| query.put(proposal, cx));
        self.messages.update(cx, |query, cx| query.refetch(cx));
        sdi_ui::touch([Family::Proposals, Family::Decisions, Family::Executions], cx);
    }

    fn actions(&self, proposal: &Arc<Proposal>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if !states::is_open(proposal.status) {
            let execution = proposal.execution_id.clone();
            return execution
                .map(|id| {
                    button("execution", "Open the execution")
                        .on_click(move |_, _, cx| sdi_ui::go(Route::execution(id.clone()), cx))
                        .into_any_element()
                })
                .into_iter()
                .collect();
        }
        let off = needs(Role::Member, cx);
        let id = proposal.id.clone();
        let reject = button("reject", "Reject")
            .on_click(cx.listener(move |_, _, window, cx| {
                let (page, id) = (cx.entity(), id.clone());
                let view = cx.new(|cx| decide::Reject::new(page, id, window, cx));
                open_dialog("Reject this proposal?", dp(420.), view, window, cx);
            }))
            .off(off.clone());
        let nothing = proposal
            .options
            .is_empty()
            .then(|| "This proposal has no options".into());
        let proposal = proposal.clone();
        let accept = primary("accept", "Accept")
            .on_click(cx.listener(move |this, _, window, cx| {
                let Some(option) = focus(&proposal, this.chosen.as_deref()).cloned() else {
                    return;
                };
                let title = format!("Accept “{}”?", option.title);
                let page = cx.entity();
                let view = cx.new(|_| decide::Accept::new(page, &proposal, option));
                open_dialog(title, dp(460.), view, window, cx);
            }))
            .off(off.or(nothing));
        vec![reject, accept]
    }

    fn facts(&self, proposal: &Proposal, cx: &Context<Self>) -> Vec<AnyElement> {
        let projects = self.projects.read(cx).value().cloned().unwrap_or_default();
        let project = projects.iter().find(|p| p.id == proposal.project_id);
        let mut facts = vec![link(
            Route::project(proposal.project_id.clone(), ProjectTab::Proposals),
            project.map_or("Project".into(), |p| p.name.clone()),
            cx,
        )];
        let words = |text: String| div().child(text).into_any_element();
        if let Some(budget) = budget::of(proposal) {
            facts.push(words(format!("Budget {}", monthly(budget))));
        }
        if proposal.revision > 1 {
            facts.push(words(format!("Ranked {} times", words::number(proposal.revision))));
        }
        facts.push(cell::ago(proposal.updated_at, cx));
        if let Some(writing) = self.writing {
            facts.push(writing.status().into_any_element());
        }
        facts
    }

    /// What it is about, in the words of the server and of who asked.
    fn about(&self, proposal: &Proposal, cx: &Context<Self>) -> AnyElement {
        let p = palette(cx);
        let asked = proposal.prompt.as_ref().filter(|prompt| !prompt.trim().is_empty());
        let replaced = (proposal.status == ProposalStatus::Superseded).then(|| {
            let text = "A newer proposal has taken the place of this one. It is kept to look things up.";
            note(Tone::Quiet, text, None, cx)
        });
        v_flex()
            .w_full()
            .px(theme::SM)
            .gap(theme::MD)
            .child(
                v_flex()
                    .max_w(theme::READING_WIDTH)
                    .gap(theme::XS)
                    .line_height(relative(1.5))
                    .child(proposal.summary.clone())
                    .when_some(asked, |s, asked| {
                        s.child(div().text_color(p.dim).child(format!("Asked for: “{}”", asked.trim())))
                    }),
            )
            .children(replaced)
            .text_size(theme::BODY)
            .into_any_element()
    }

    fn body(&self, proposal: &Proposal, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(option) = focus(proposal, self.chosen.as_deref()) else {
            let text = "Nothing in the catalog and in your patterns suits the request. Generate another one with \
                        other words.";
            return note(Tone::Warn, text, None, cx);
        };
        let main = stack([
            Frame::new("Options")
                .count(proposal.options.len())
                .flush()
                .child(self.options(proposal, &option.id, cx))
                .into_any_element(),
            self.option(proposal, option, cx),
        ]);
        let mut aside = vec![self.talk(proposal, cx)];
        if !proposal.constraints.is_empty() {
            let messages = self.messages.read(cx).value().cloned().unwrap_or_default();
            aside.push(talk::agreed(&proposal.constraints, &messages, cx));
        }
        columns(main, stack(aside), window, cx)
    }
}

impl Render for ProposalView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let known = self.proposal.read(cx).value().cloned();
        let title = known
            .as_ref()
            .map_or("Proposal".into(), |p| states::proposal_kind(p.kind));
        let mut page = Page::new(title);
        if let Some(proposal) = &known {
            page = page
                .heading(proposal.title.clone())
                .lead(states::proposal(proposal.status))
                .facts(self.facts(proposal, cx))
                .actions(self.actions(proposal, cx))
                .child(self.about(proposal, cx));
        }
        let query = self.proposal.clone();
        page.child(region(&query, Shape::Rows(5), cx, |proposal, cx| {
            self.body(proposal, window, cx)
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_follows_the_recommendation_until_somebody_clicks() {
        let option = |id: &str, rank| ProposalOption {
            id: id.into(),
            rank,
            ..Default::default()
        };
        let mut proposal = Proposal {
            options: vec![option("b", 2), option("a", 1), option("c", 3)],
            recommended_option_id: "a".into(),
            ..Default::default()
        };
        let open = |proposal: &Proposal, chosen| focus(proposal, chosen).map(|o| o.id.clone());
        assert_eq!(open(&proposal, None).as_deref(), Some("a"));
        assert_eq!(open(&proposal, Some("c")).as_deref(), Some("c"));
        assert_eq!(open(&proposal, Some("gone")).as_deref(), Some("a"));
        proposal.recommended_option_id = "b".into();
        assert_eq!(open(&proposal, None).as_deref(), Some("b"));
        proposal.accepted_option_id = Some("c".into());
        assert_eq!(open(&proposal, None).as_deref(), Some("c"));
        proposal.options.clear();
        assert_eq!(open(&proposal, None), None);
    }

    #[test]
    fn the_steps_of_the_writing_are_read_from_the_workspaces_events() {
        let event = |action: &str, step: &str| PlatformEvent {
            action: action.into(),
            data: [("step".to_owned(), step.to_owned())].into(),
            ..Default::default()
        };
        assert_eq!(Writing::of(&event("progress", "ranking")), Some(Writing::Ranking));
        assert_eq!(Writing::of(&event("updated", "done")), Some(Writing::Ready));
        assert_eq!(Writing::of(&event("updated", "ranking")), None);
        assert_eq!(Writing::of(&PlatformEvent::default()), None);
    }
}
