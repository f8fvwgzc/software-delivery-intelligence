//! One decision, whole: what holds, why, where it came from, and whether something replaced it.

use gpui::{
    AnyElement, App, AppContext as _, ClickEvent, Context, Entity, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Window, div, relative,
};
use gpui_component::{WindowExt as _, h_flex, v_flex};
use sdi_client::models::{Decision, DecisionSource, DecisionStatus, Project, Role, SupersedeDecisionRequest};
use sdi_ui::parts::{
    Confirm, Facts, Off as _, Person, Shape, Tag, Tone, button, confirm, does, empty, note, open_sheet, outdent,
    region, section,
};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{Family, ProjectTab, Query, Route, Work, Working, go, icons, needs, toast, touch, words};

use super::{fetch, reach};
use crate::projects;

struct DecisionSheet {
    id: String,
    /// Every decision, also those that were replaced: there is no question for a single one.
    all: Entity<Query<Vec<Decision>>>,
    projects: Entity<Query<Vec<Project>>>,
    work: Work,
}

impl Working for DecisionSheet {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

/// Opens a decision at the right.
pub fn open(id: &str, window: &mut Window, cx: &mut App) {
    let id = id.to_owned();
    let view = cx.new(|cx| {
        let all = Query::new(fetch(true), cx);
        let projects = Query::new(projects(), cx);
        cx.observe(&all, |_, _, cx| cx.notify()).detach();
        cx.observe(&projects, |_, _, cx| cx.notify()).detach();
        DecisionSheet {
            id,
            all,
            projects,
            work: Work::default(),
        }
    });
    open_sheet("Decision", dp(500.), view, window, cx);
}

/// Where a decision came from.
fn source(source: DecisionSource) -> &'static str {
    match source {
        DecisionSource::Manual => "Written down by hand",
        DecisionSource::Negotiation => "A negotiation",
        DecisionSource::ProposalAccepted => "An accepted proposal",
        DecisionSource::QuestionAnswered => "An answered question",
        _ => "Unknown",
    }
}

/// A link that also closes the sheet: it covers what it leads to.
fn away(id: &'static str, route: Route, words: impl Into<SharedString>, cx: &App) -> AnyElement {
    let leave = move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
        window.close_sheet(cx);
        go(route.clone(), cx);
    };
    does(id, words, leave, cx)
}

impl DecisionSheet {
    fn retire(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.id.clone();
        self.act(
            "retire",
            move |api| api.supersede_decision(&id, &SupersedeDecisionRequest { superseded_by: None }),
            |this, _, window, cx| {
                this.all.update(cx, |query, cx| query.refetch(cx));
                touch([Family::Decisions], cx);
                toast::ok("The decision no longer holds", window, cx);
            },
            window,
            cx,
        );
    }

    fn whole(&self, decision: &Decision, all: &[Decision], cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let project = decision.project_id.as_deref().and_then(|id| {
            let projects = self.projects.read(cx).value()?;
            let project = projects.iter().find(|p| p.id == id)?;
            Some((project.id.clone(), project.name.clone()))
        });
        let replaced = (decision.status == DecisionStatus::Superseded).then(|| {
            let by = decision
                .superseded_by
                .as_deref()
                .and_then(|by| all.iter().find(|d| d.id == by));
            let when = decision
                .superseded_at
                .map_or(String::new(), |at| format!(" since {}", words::day(at)));
            let show = by.map(|by| {
                let id = by.id.clone();
                button("show-newer", "Show the newer one")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.id.clone_from(&id);
                        cx.notify();
                    }))
                    .into_any_element()
            });
            let text = match by {
                Some(by) => format!("It no longer holds{when}. “{}” replaced it.", by.title),
                None => format!("It no longer holds{when}. It is kept for the record."),
            };
            note(Tone::Quiet, text, show, cx)
        });
        let reasons = (!decision.reasons.is_empty()).then(|| {
            v_flex()
                .child(section("Why", None, cx))
                .children(decision.reasons.iter().map(|reason| {
                    h_flex()
                        .items_start()
                        .px(theme::SM)
                        .py(dp(3.))
                        .gap(theme::SM)
                        .child(div().text_color(p.dim).child("–"))
                        .child(div().flex_1().min_w_0().child(reason.clone()))
                }))
        });
        let from = h_flex()
            .flex_wrap()
            .gap(theme::SM)
            .child(source(decision.source))
            .children(
                decision
                    .proposal_id
                    .clone()
                    .map(|id| away("to-proposal", Route::proposal(id), "Open the proposal", cx)),
            );
        let tags = (!decision.tags.is_empty()).then(|| {
            h_flex()
                .flex_wrap()
                .gap(theme::XS)
                .children(decision.tags.iter().map(|tag| Tag::new(tag.clone()).mono()))
        });
        let holds_for = match project {
            Some((id, name)) => away("to-project", Route::project(id, ProjectTab::Understanding), name, cx),
            None => div().child(reach(decision.scope)).into_any_element(),
        };
        let facts = Facts::new()
            .label_width(dp(96.))
            .fact("Holds for", holds_for)
            .fact("Came from", from)
            .fact("Approved by", Person::new(decision.approved_by.clone()))
            .text("Recorded", words::when(decision.created_at))
            .maybe("Tags", tags);
        let retire = (decision.status == DecisionStatus::Active).then(|| {
            h_flex().px(theme::SM).child(
                button("retire", "It no longer holds…")
                    .loading(self.work.is("retire"))
                    .on_click(cx.listener(|_, _, window, cx| {
                        let view = cx.entity();
                        confirm(
                            Confirm::new(
                                "Does it no longer hold?",
                                "Proposals are ranked without it from now on. It stays in the record, and cannot be \
                                 put back: record a new decision instead.",
                                "It no longer holds",
                            )
                            .danger(),
                            move |window, cx| view.update(cx, |this, cx| this.retire(window, cx)),
                            window,
                            cx,
                        );
                    }))
                    .off(needs(Role::Member, cx)),
            )
        });
        outdent(
            v_flex()
                .w_full()
                .pb(theme::XXL)
                .gap(theme::XL)
                .text_size(theme::BODY)
                .line_height(relative(1.45))
                .children(replaced)
                .child(
                    v_flex()
                        .px(theme::SM)
                        .gap(theme::XS)
                        .child(
                            div()
                                .text_size(theme::HEADING)
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .child(decision.title.clone()),
                        )
                        .children((!decision.statement.is_empty()).then(|| div().child(decision.statement.clone()))),
                )
                .children(reasons)
                .child(div().px(theme::SM).child(facts))
                .children(retire),
        )
        .into_any_element()
    }
}

impl Render for DecisionSheet {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        region(&self.all, Shape::Text(6), cx, |all, cx| {
            match all.iter().find(|d| d.id == self.id) {
                Some(decision) => self.whole(decision, all, cx),
                None => empty(
                    icons::decisions(),
                    "Not here any more",
                    "This decision is no longer in the record.",
                    None,
                    cx,
                ),
            }
        })
    }
}
