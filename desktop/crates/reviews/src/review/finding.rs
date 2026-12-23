//! The finding at the right: what is wrong and where, its code, the fix, and the two buttons.

use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, relative,
};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::{h_flex, v_flex};
use sdi_client::models::{Finding, FindingDecision, Review, ReviewStatus, Role};
use sdi_ui::parts::{
    Frame, Off as _, Person, Shape, Status, Tone, button, code_block, ghost, language_of, line, link, markdown, mono,
    note, open_url, primary, region,
};
use sdi_ui::theme::{self, palette};
use sdi_ui::{Route, Working as _, needs, words};

use super::{ReviewView, code};
use crate::looks;

/// Who wrote the replacement, for the one who is about to accept it.
fn written_by(finding: &Finding) -> &'static str {
    match finding.suggestion_source.as_deref() {
        Some("model") if looks::is_open(finding) => "Drafted by the model: read it before you accept",
        Some("model") => "Drafted by the model",
        _ => "Exact, from the rule",
    }
}

impl ReviewView {
    pub(super) fn detail(&self, review: &Review, finding: &Finding, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let title = div()
            .flex_1()
            .min_w_0()
            .pt(theme::dp(3.))
            .text_size(theme::HEADING)
            .line_height(relative(1.35))
            .font_weight(FontWeight::SEMIBOLD)
            .child(finding.title.clone());
        let head = v_flex()
            .flex_none()
            .w_full()
            .px(theme::SM)
            .pb(theme::MD)
            .gap(theme::dp(6.))
            .child(
                h_flex().items_start().gap(theme::MD).child(title).child(
                    h_flex()
                        .flex_none()
                        .gap(theme::SM)
                        .children(self.decide(review, finding, cx)),
                ),
            )
            .child(
                h_flex()
                    .min_w_0()
                    .flex_wrap()
                    .gap_x(theme::MD)
                    .gap_y(theme::XS)
                    .text_size(theme::CAPTION)
                    .text_color(p.dim)
                    .child(looks::severity(finding.severity))
                    .child(self.place(review, finding, cx))
                    .child(mono(finding.rule.clone(), cx)),
            )
            .children(decided(finding, cx));
        let body = v_flex()
            .id(SharedString::from(format!("detail-{}", finding.id)))
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.detail_scroll)
            .child(
                v_flex()
                    .w_full()
                    .gap(theme::LG)
                    .pb(theme::XL)
                    .child(div().px(theme::SM).child(markdown(
                        SharedString::from(format!("evidence-{}", finding.id)),
                        finding.detail.clone(),
                        cx,
                    )))
                    .children(self.code(review, finding, cx)),
            );
        v_flex()
            .size_full()
            .child(head)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(body)
                    .vertical_scrollbar(&self.detail_scroll),
            )
            .into_any_element()
    }

    /// The path and the lines, open on GitHub at the commit that was read.
    fn place(&self, review: &Review, finding: &Finding, cx: &Context<Self>) -> AnyElement {
        let words = looks::place(&finding.path, finding.line, finding.end_line);
        let pull = self.pull.as_ref().and_then(|pull| pull.read(cx).value().cloned());
        let url = pull.and_then(|pull| code::on_github(&pull.summary.html_url, &review.head_sha, finding));
        let place = match url {
            Some(url) => open_url(url, words, cx),
            None => line(words).into_any_element(),
        };
        div()
            .min_w_0()
            .max_w_full()
            .font_family(theme::mono(cx))
            .child(place)
            .into_any_element()
    }

    fn decide(&self, review: &Review, finding: &Finding, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let state = match finding.decision {
            FindingDecision::Accepted => Some(Status::new("Accepted", Tone::Good)),
            FindingDecision::Dismissed => Some(Status::new("Dismissed", Tone::Quiet)),
            _ if review.status == ReviewStatus::Published => Some(Status::new("Not decided", Tone::Quiet)),
            _ => None,
        };
        let mut parts: Vec<AnyElement> = state
            .into_iter()
            .map(|state| h_flex().h(theme::dp(26.)).child(state).into_any_element())
            .collect();
        if review.status != ReviewStatus::Proposed {
            return parts;
        }
        let off = needs(Role::Member, cx);
        let busy = self.work.is(&format!("accept-{}", finding.id));
        let accept = cx.listener(|this, _, window, cx| this.accept(window, cx));
        let dismiss = cx.listener(|this, _, window, cx| this.ask(FindingDecision::Dismissed, window, cx));
        let note = cx.listener(|this, _, window, cx| this.ask(FindingDecision::Accepted, window, cx));
        match finding.decision {
            FindingDecision::Accepted => {
                let words = if finding.decision_note.as_deref().is_none_or(str::is_empty) {
                    "Add a note"
                } else {
                    "Change the note"
                };
                parts.push(ghost("note", words).on_click(note).off(off.clone()));
                parts.push(button("dismiss", "Dismiss instead").on_click(dismiss).off(off));
            }
            FindingDecision::Dismissed => {
                parts.push(
                    button("accept", "Accept instead")
                        .loading(busy)
                        .on_click(accept)
                        .off(off),
                );
            }
            _ => {
                parts.push(button("dismiss", "Dismiss").on_click(dismiss).off(off.clone()));
                parts.push(primary("accept", "Accept").loading(busy).on_click(accept).off(off));
            }
        }
        parts
    }

    /// The change with the finding in it, or with the fix in its place.
    fn code(&self, review: &Review, finding: &Finding, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let patch = self.code.as_ref().and_then(|(_, view)| view.clone());
        let language = language_of(&finding.path);
        let fixed = looks::is_replacement(finding);
        let mut frames = Vec::new();
        if fixed {
            let mut frame = Frame::new("Suggested fix").hint(written_by(finding));
            if let Some(run) = &finding.fix_execution_id {
                frame = frame.action(link(Route::execution(run.clone()), "In the fix run", cx));
            }
            let text = finding.suggestion.clone().unwrap_or_default();
            frames.push(match patch {
                Some(patch) => frame.child(patch),
                None => frame.child(code_block("suggestion", &text, language, cx)),
            });
        } else if let Some(patch) = patch {
            frames.push(Frame::new("In the change").child(patch));
        } else if finding.line > 0
            && let Some(reading) = self.reading(cx)
        {
            frames.push(Frame::new("In the change").child(reading));
        }
        if let Some(example) = finding.suggestion.as_deref().filter(|_| !fixed) {
            let frame = Frame::new("Example").hint("To adapt by hand: it is never committed");
            frames.push(frame.child(code_block("example", example, language, cx)));
        }
        let can_draft = finding.can_draft_fix && !fixed && review.status == ReviewStatus::Proposed;
        if can_draft {
            let id = finding.id.clone();
            let key = format!("draft-{id}");
            let draft = ghost("draft", "Draft a fix")
                .loading(self.work.is(&key))
                .on_click(cx.listener(move |this, _, window, cx| this.draft(&id, window, cx)))
                .off(needs(Role::Member, cx));
            let hint = "The model can write one for these lines. You still decide.";
            frames.push(Frame::new("No fix yet").hint(hint).action(draft));
        }
        let mut parts: Vec<AnyElement> = frames.into_iter().map(IntoElement::into_any_element).collect();
        let refused = self.refused.as_ref().filter(|(id, _)| *id == finding.id);
        if let Some((_, why)) = refused.filter(|_| can_draft) {
            parts.push(
                div()
                    .px(theme::SM)
                    .child(note(Tone::Bad, why.clone(), None, cx))
                    .into_any_element(),
            );
        }
        parts
    }

    /// The change is on its way, or GitHub did not give it. Nothing when it does not have the lines.
    fn reading(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let pull = self.pull.clone()?;
        if pull.read(cx).value().is_some() {
            return None;
        }
        Some(region(&pull, Shape::Block(theme::dp(120.)), cx, |_, _| {
            div().into_any_element()
        }))
    }

    /// Asks the model for the lines. It changes no decision; a refusal names the switch to turn on.
    fn draft(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let (id, of) = (id.to_owned(), SharedString::from(id.to_owned()));
        self.refused = None;
        self.act_or(
            format!("draft-{id}"),
            move |api| api.draft_fix(&id),
            |this, finding, _, cx| {
                if let Some(review) = this.value(cx) {
                    let review = super::order::with_finding(&review, finding);
                    this.review.update(cx, |query, cx| query.put(review, cx));
                }
            },
            |this, error, _, _| this.refused = Some((of, error.to_string().into())),
            window,
            cx,
        );
    }
}

/// Who decided, when, and in which words.
fn decided(finding: &Finding, cx: &Context<ReviewView>) -> Option<AnyElement> {
    if looks::is_open(finding) {
        return None;
    }
    let by = finding.decided_by.clone()?;
    let dim = palette(cx).dim;
    let note = finding.decision_note.clone().filter(|note| !note.trim().is_empty());
    Some(
        h_flex()
            .min_w_0()
            .items_start()
            .gap(theme::SM)
            .text_size(theme::CAPTION)
            .line_height(relative(1.45))
            .child(h_flex().flex_none().child(Person::new(by)))
            .children(
                finding
                    .decided_at
                    .map(|at| div().flex_none().text_color(dim).child(words::ago(at))),
            )
            .children(note.map(|note| div().min_w_0().child(note)))
            .into_any_element(),
    )
}
