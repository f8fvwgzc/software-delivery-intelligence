//! Publishing: the verdict is chosen, and what GitHub will get is read before it is sent.

use std::sync::Arc;

use gpui::{
    AnyElement, App, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div,
};
use gpui_component::button::ButtonVariants as _;
use gpui_component::{h_flex, v_flex};
use sdi_client::models::{Finding, FindingDecision, PublishReviewRequest, Review};
use sdi_ui::parts::{Field, Tone, button, close_dialog, dialog_body, markdown, note, primary, segmented};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{Query, Work, Working, toast, words};

use super::fixes::places;
use crate::looks;

/// What a review says on GitHub: the word of the API, its name, and what it does there.
const VERDICTS: [(&str, &str, &str); 3] = [
    ("comment", "Comment", "Posted without a verdict."),
    (
        "request_changes",
        "Request changes",
        "GitHub blocks the merge until a new review lifts it, where the branch asks for reviews.",
    ),
    ("approve", "Approve", "Counts as an approval on GitHub."),
];

pub struct Publish {
    review: Arc<Review>,
    query: Entity<Query<Review>>,
    verdict: usize,
    error: Option<SharedString>,
    work: Work,
}

impl Working for Publish {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

/// Accepted findings: those that become a comment at their line, and those about a whole file, which
/// GitHub cannot hold and the text names instead.
fn posted(review: &Review) -> (Vec<&Finding>, Vec<&Finding>) {
    review
        .findings
        .iter()
        .filter(|f| f.decision == FindingDecision::Accepted)
        .partition(|f| f.line > 0)
}

impl Publish {
    pub fn new(review: Arc<Review>, query: Entity<Query<Review>>) -> Self {
        Self {
            review,
            query,
            verdict: 0,
            error: None,
            work: Work::default(),
        }
    }

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.review.id.clone();
        let body = PublishReviewRequest {
            event: Some(VERDICTS[self.verdict].0.into()),
        };
        self.error = None;
        self.act_or(
            "publish",
            move |api| api.publish_review(&id, &body),
            |this, review, window, cx| {
                close_dialog(window, cx);
                toast::ok(format!("The review of #{} is on GitHub", review.pr_number), window, cx);
                this.query.update(cx, |query, cx| query.put(review, cx));
            },
            |this, error, _, _| this.error = Some(error.to_string().into()),
            window,
            cx,
        );
    }

    /// The summary as it is posted.
    fn text(&self, cx: &App) -> AnyElement {
        let summary = self.review.summary.clone().unwrap_or_default();
        if summary.trim().is_empty() {
            return div()
                .text_color(palette(cx).dim)
                .child("There is no summary.")
                .into_any_element();
        }
        div()
            .id("text")
            .w_full()
            .max_h(dp(150.))
            .overflow_y_scroll()
            .px(theme::MD)
            .py(theme::SM)
            .rounded(theme::RADIUS_ROW)
            .bg(palette(cx).muted)
            .child(markdown("summary-text", summary, cx))
            .into_any_element()
    }
}

impl Render for Publish {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (comments, named) = posted(&self.review);
        let pick = cx.listener(|this, ix: &usize, _, cx| {
            this.verdict = *ix;
            cx.notify();
        });
        let labels = VERDICTS.map(|(_, label, _)| label);
        let verdict = segmented("verdict", labels, self.verdict, move |ix, window, cx| {
            pick(&ix, window, cx);
        });
        let open = self.review.findings.iter().filter(|f| looks::is_open(f)).count();
        let left_out = (open > 0).then(|| {
            let words = match open {
                1 => "1 finding is not decided. It is not posted, and cannot be decided afterwards.".to_owned(),
                n => format!("{n} findings are not decided. They are not posted, and cannot be decided afterwards."),
            };
            note(Tone::Warn, words, None, cx)
        });
        let mut comment = Field::new(
            words::counted(comments.len(), "comment"),
            if comments.is_empty() {
                let words = "No accepted finding points at a line.";
                div().text_color(palette(cx).dim).child(words).into_any_element()
            } else {
                places(&comments, cx)
            },
        );
        if !named.is_empty() {
            comment = comment.hint(match named.len() {
                1 => "1 more finding is about a whole file: the text names it.".to_owned(),
                n => format!("{n} more findings are about whole files: the text names them."),
            });
        }
        let content = v_flex()
            .gap(theme::LG)
            .child(Field::new("Verdict", h_flex().child(verdict)).hint(VERDICTS[self.verdict].2))
            .child(Field::new("Text", self.text(cx)))
            .child(comment)
            .children(left_out)
            .children(self.error.clone().map(|error| note(Tone::Bad, error, None, cx)));
        dialog_body(
            content,
            [
                button("keep", "Not yet")
                    .ghost()
                    .on_click(|_, window, cx| close_dialog(window, cx))
                    .into_any_element(),
                primary("publish", "Publish")
                    .loading(self.work.is("publish"))
                    .on_click(cx.listener(|this, _, window, cx| this.send(window, cx)))
                    .into_any_element(),
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_accepted_findings_are_posted_and_files_are_named_in_the_text() {
        let finding = |line, decision| Finding {
            line,
            decision,
            ..Default::default()
        };
        let review = Review {
            findings: vec![
                finding(4, FindingDecision::Accepted),
                finding(0, FindingDecision::Accepted),
                finding(9, FindingDecision::Dismissed),
                finding(9, FindingDecision::Pending),
            ],
            ..Default::default()
        };
        let (comments, named) = posted(&review);
        assert_eq!((comments.len(), named.len()), (1, 1));
        assert_eq!(comments[0].line, 4);
    }
}
