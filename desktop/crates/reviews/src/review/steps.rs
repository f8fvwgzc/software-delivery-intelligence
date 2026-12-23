//! What a review does, step by step: shown while it runs, and when it stopped before its end.

use chrono::TimeDelta;
use gpui::{AnyElement, App, IntoElement, ParentElement as _, SharedString, Styled as _, div};
use gpui_component::{h_flex, v_flex};
use sdi_client::models::Review;
use sdi_ui::parts::{Frame, Tone, dot};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::words;

/// The steps until there is something to decide. Deciding and publishing are the page itself.
const STEPS: [(&str, &str, &str); 3] = [
    (
        "context",
        "Read the change",
        "The files, the diff and the parts of the project they touch",
    ),
    (
        "analyze",
        "Look for problems",
        "Secrets, security, dependencies, Docker, CI, tests and correctness",
    ),
    (
        "summary",
        "Write the summary",
        "What it is for, what it changes and what to check",
    ),
];

struct Step {
    key: &'static str,
    label: &'static str,
    detail: SharedString,
    took: Option<String>,
    tone: Tone,
    busy: bool,
}

/// The server's words are in the middle of a sentence: "no findings".
fn sentence(words: &str) -> String {
    let mut chars = words.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// The steps with what the server says about each; those it has not reached say what they will do.
fn steps(review: &Review) -> Vec<Step> {
    STEPS
        .into_iter()
        .map(|(key, label, hint)| {
            let step = review.steps.iter().find(|s| s.key == key);
            let status = step.map(|s| s.status.as_str()).unwrap_or_default();
            let (tone, busy) = match status {
                "done" => (Tone::Good, false),
                "running" => (Tone::Accent, true),
                "failed" => (Tone::Bad, false),
                _ => (Tone::Quiet, false),
            };
            let detail = step.map(|s| s.detail.trim()).filter(|d| !d.is_empty());
            Step {
                key,
                label,
                detail: detail.map_or_else(|| hint.to_owned(), sentence).into(),
                took: step
                    .filter(|s| s.duration_ms > 0)
                    .map(|s| words::duration(TimeDelta::milliseconds(s.duration_ms))),
                tone,
                busy,
            }
        })
        .collect()
}

pub fn frame(review: &Review, cx: &App) -> AnyElement {
    let p = palette(cx);
    let rows = steps(review).into_iter().map(|step| {
        h_flex()
            .w_full()
            .items_start()
            .px(theme::SM)
            .py(dp(10.))
            .gap(theme::MD)
            .border_t_1()
            .border_color(p.hairline)
            .child(
                h_flex()
                    .flex_none()
                    .h(dp(18.))
                    .child(dot(step.key, step.tone, step.busy, &p)),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(dp(2.))
                    .child(div().text_size(theme::BODY).child(step.label))
                    .child(div().text_size(theme::CAPTION).text_color(p.dim).child(step.detail)),
            )
            .children(step.took.map(|took| {
                div()
                    .flex_none()
                    .text_size(theme::CAPTION)
                    .text_color(p.dim)
                    .font_features(theme::tabular())
                    .child(took)
            }))
    });
    Frame::new("Steps")
        .hint("Then you decide what reaches GitHub")
        .flush()
        .children(rows.map(IntoElement::into_any_element))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use sdi_client::models::ReviewStep;

    use super::*;

    #[test]
    fn steps_the_server_did_not_reach_are_still_there() {
        let step = |key: &str, status: &str, detail: &str| ReviewStep {
            key: key.into(),
            status: status.into(),
            detail: detail.into(),
            ..Default::default()
        };
        let review = Review {
            steps: vec![step("context", "done", "no files"), step("analyze", "running", "")],
            ..Default::default()
        };
        let steps = steps(&review);
        assert_eq!(steps.len(), STEPS.len());
        assert_eq!((steps[0].tone, &*steps[0].detail), (Tone::Good, "No files"));
        assert_eq!((steps[1].busy, &*steps[1].detail), (true, STEPS[1].2));
        assert_eq!((steps[2].tone, steps[2].busy), (Tone::Quiet, false));
    }
}
