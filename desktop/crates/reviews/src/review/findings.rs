//! The findings: the list at the left, the chosen one at the right, and the keys that go through them.

use std::sync::Arc;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::{h_flex, v_flex};
use sdi_client::models::{DecideFindingRequest, Finding, FindingDecision, Review, ReviewStatus, Role};
use sdi_ui::parts::{Frame, ListRow, PatchView, empty, line, more_rows, open_dialog};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{Working as _, can, icons, words};

use super::order::{self, Line};
use super::{ReviewView, code, note};
use crate::looks;

/// Lines of the list at first, and how many more each time.
pub const SHOWN: usize = 100;

/// Nothing was found.
pub fn none(cx: &App) -> AnyElement {
    let text = "SDI has nothing to say about this change. What it does is in the summary.";
    Frame::new("")
        .flush()
        .child(empty(icons::ok(), "No findings", text, None, cx))
        .into_any_element()
}

impl ReviewView {
    pub(super) fn chosen<'a>(&self, review: &'a Review) -> Option<&'a Finding> {
        let id = self.chosen.as_ref()?;
        review.findings.iter().find(|f| f.id == id.as_ref())
    }

    /// Findings are decided while the review waits for it; what is on GitHub is final.
    pub(super) fn can_decide(&self, review: &Review, cx: &App) -> bool {
        review.status == ReviewStatus::Proposed && can(Role::Member, cx)
    }

    /// Makes the code of the chosen finding, unless it is there.
    pub(super) fn compose(&mut self, cx: &mut Context<Self>) {
        let patch = self.value(cx).and_then(|review| {
            let finding = self.chosen(&review)?;
            let pull = self.change(&review, cx)?;
            let file = pull.files.iter().find(|file| file.path == finding.path)?;
            code::patch(file, finding)
        });
        if self.code.as_ref().map(|(text, _)| text) != patch.as_ref() {
            self.code = patch.map(|text| {
                let view = PatchView::parse(&text, dp(420.), cx);
                (text, view)
            });
        }
    }

    pub(super) fn choose(&mut self, id: Option<String>, cx: &mut Context<Self>) {
        let (Some(id), Some(review)) = (id, self.value(cx)) else {
            return;
        };
        if self.chosen.as_ref().is_some_and(|old| *old == id) {
            return;
        }
        let is_it = |line: &Line| matches!(line, Line::Finding(ix) if review.findings[*ix].id == id);
        if let Some(at) = order::lines(&review.findings).iter().position(is_it) {
            self.limit = self.limit.max(at + 1);
            self.list_scroll.scroll_to_item(at);
        }
        self.chosen = Some(id.into());
        self.detail_scroll.set_offset(Default::default());
        self.compose(cx);
        cx.notify();
    }

    /// Up and down go through the list, A accepts, D asks why it does not apply.
    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.modifiers.modified() {
            return;
        }
        let Some(review) = self.value(cx) else { return };
        let step = |by| order::neighbour(&review.findings, self.chosen.as_deref(), by);
        match event.keystroke.key.as_str() {
            "down" | "j" => self.choose(step(1), cx),
            "up" | "k" => self.choose(step(-1), cx),
            "a" if !event.is_held => self.accept(window, cx),
            "d" if !event.is_held => self.ask(FindingDecision::Dismissed, window, cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    pub(super) fn accept(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(review) = self.value(cx).filter(|review| self.can_decide(review, cx)) else {
            return;
        };
        let Some(finding) = self.chosen(&review).filter(|f| f.decision != FindingDecision::Accepted) else {
            return;
        };
        let (id, body) = (
            finding.id.clone(),
            DecideFindingRequest {
                decision: FindingDecision::Accepted,
                note: None,
            },
        );
        self.act(
            format!("accept-{id}"),
            move |api| api.decide_finding(&id, &body),
            |this, finding, _, cx| this.decided(finding, cx),
            window,
            cx,
        );
    }

    /// Asks for the words that go with a decision.
    pub(super) fn ask(&mut self, decision: FindingDecision, window: &mut Window, cx: &mut Context<Self>) {
        let Some(review) = self.value(cx).filter(|review| self.can_decide(review, cx)) else {
            return;
        };
        let Some(finding) = self.chosen(&review).cloned() else {
            return;
        };
        let title = match decision {
            FindingDecision::Dismissed => "Dismiss this finding?",
            _ => "Add a note to the comment",
        };
        let page = cx.entity();
        let view = cx.new(|cx| note::Note::new(finding, decision, page, window, cx));
        open_dialog(title, dp(420.), view, window, cx);
    }

    /// A decision is there: it is shown at once, and the next open finding comes up.
    pub(super) fn decided(&mut self, finding: Finding, cx: &mut Context<Self>) {
        let Some(review) = self.value(cx) else { return };
        let was_open = review.findings.iter().any(|f| f.id == finding.id && looks::is_open(f));
        let here = self.chosen.as_ref().is_some_and(|id| *id == finding.id);
        let review = order::with_finding(&review, finding);
        let next = (was_open && here).then(|| order::next_open(&review.findings, self.chosen.as_deref()));
        self.review.update(cx, |query, cx| query.put(review, cx));
        self.choose(next.flatten(), cx);
    }

    pub(super) fn findings(&self, review: &Arc<Review>, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let width = if theme::room(window, cx) < 860. { 250. } else { 340. };
        h_flex()
            .id("findings")
            .w_full()
            .flex_1()
            .min_h_0()
            .items_stretch()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .child(
                v_flex()
                    .flex_none()
                    .w(dp(width))
                    .min_h_0()
                    .pr(theme::SM)
                    .border_r_1()
                    .border_color(p.hairline)
                    .child(self.list(review, cx))
                    .children(self.progress(review, cx)),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .pl(theme::MD)
                    .children(self.chosen(review).map(|finding| self.detail(review, finding, cx))),
            )
            .into_any_element()
    }

    fn list(&self, review: &Review, cx: &mut Context<Self>) -> AnyElement {
        let lines = order::lines(&review.findings);
        let rest = lines.len().saturating_sub(self.limit);
        let rows: Vec<AnyElement> = lines
            .iter()
            .take(self.limit)
            .map(|line| match *line {
                Line::Head(severity, count) => h_flex()
                    .flex_none()
                    .h(dp(32.))
                    .pt(dp(4.))
                    .px(theme::SM)
                    .gap(theme::ICON_GAP)
                    .text_size(theme::CAPTION)
                    .text_color(palette(cx).dim)
                    .child(looks::severity(severity))
                    .child(words::number(count as i64))
                    .into_any_element(),
                Line::Finding(ix) => self.row(&review.findings[ix], cx).into_any_element(),
            })
            .collect();
        let more = (rest > 0).then(|| {
            let all = cx.listener(|this, _, _, cx| {
                this.limit += SHOWN;
                cx.notify();
            });
            more_rows("more-findings", format!("Show {} more", rest.min(SHOWN)), all, cx)
        });
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(
                v_flex()
                    .id("findings-list")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.list_scroll)
                    .children(rows)
                    .children(more),
            )
            .vertical_scrollbar(&self.list_scroll)
            .into_any_element()
    }

    fn row(&self, finding: &Finding, cx: &mut Context<Self>) -> ListRow {
        let dim = palette(cx).dim;
        let id = finding.id.clone();
        let decided = match finding.decision {
            FindingDecision::Accepted => Some("Accepted"),
            FindingDecision::Dismissed => Some("Dismissed"),
            _ => None,
        };
        let title = line(finding.title.clone()).when(decided.is_some(), |s| s.text_color(dim));
        ListRow::with(SharedString::from(format!("finding-{id}")), title)
            .detail(looks::place(
                looks::file_name(&finding.path),
                finding.line,
                finding.end_line,
            ))
            .selected(self.chosen.as_ref().is_some_and(|chosen| *chosen == id))
            .on_click(cx.listener(move |this, _, window, cx| {
                window.focus(&this.focus, cx);
                this.choose(Some(id.clone()), cx);
            }))
            .map(|row| match decided {
                Some(word) => row.trail(word),
                None => row,
            })
    }

    /// How far one is, and the keys, under the list.
    fn progress(&self, review: &Review, cx: &App) -> Option<AnyElement> {
        if review.status != ReviewStatus::Proposed {
            return None;
        }
        let p = palette(cx);
        let open = review.findings.iter().filter(|f| looks::is_open(f)).count();
        let words = match open {
            0 => "All decided".to_owned(),
            n => format!("{n} to decide"),
        };
        let keys = (open > 0 && self.can_decide(review, cx)).then_some("↑ ↓ · A accept · D dismiss");
        Some(
            h_flex()
                .flex_none()
                .h(dp(28.))
                .px(theme::SM)
                .gap(theme::SM)
                .justify_between()
                .border_t_1()
                .border_color(p.hairline)
                .text_size(theme::CAPTION)
                .text_color(p.dim)
                .child(div().flex_none().child(words))
                .children(keys.map(|keys| div().min_w_0().truncate().text_size(theme::LABEL).child(keys)))
                .into_any_element(),
        )
    }
}
