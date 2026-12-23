//! Applying the fixes: which lines one commit changes, on which branch, and what it waits for.

use std::sync::Arc;

use gpui::{
    AnyElement, App, Context, Entity, IntoElement, ParentElement as _, Render, SharedString, Styled as _, Window, div,
};
use gpui_component::button::ButtonVariants as _;
use gpui_component::{h_flex, v_flex};
use sdi_client::models::{Finding, Review};
use sdi_ui::parts::{Tone, button, cell, close_dialog, dialog_body, note, primary};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{Family, Query, Work, Working, toast, touch, words};

use super::order::is_ready;
use crate::looks;

/// Findings a dialog names before it counts the rest.
const NAMED: usize = 6;

/// Findings by their title and place.
pub fn places(findings: &[&Finding], cx: &App) -> AnyElement {
    let p = palette(cx);
    let rows = findings.iter().take(NAMED).map(|finding| {
        let place = looks::place(looks::file_name(&finding.path), finding.line, finding.end_line);
        h_flex()
            .w_full()
            .h(dp(28.))
            .gap(theme::MD)
            .border_t_1()
            .border_color(p.hairline)
            .child(div().flex_1().min_w_0().child(cell::text(finding.title.clone())))
            .child(div().flex_none().max_w(dp(200.)).child(cell::mono(place, cx)))
    });
    let rest = findings.len().saturating_sub(NAMED);
    v_flex()
        .w_full()
        .text_size(theme::CAPTION)
        .children(rows)
        .children((rest > 0).then(|| {
            div()
                .py(theme::XS)
                .border_t_1()
                .border_color(p.hairline)
                .text_color(p.dim)
                .child(format!("and {rest} more"))
        }))
        .into_any_element()
}

pub struct Apply {
    review: Arc<Review>,
    query: Entity<Query<Review>>,
    /// Empty while the pull request is not read.
    branch: String,
    error: Option<SharedString>,
    work: Work,
}

impl Working for Apply {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

impl Apply {
    pub fn new(review: Arc<Review>, query: Entity<Query<Review>>, branch: String) -> Self {
        Self {
            review,
            query,
            branch,
            error: None,
            work: Work::default(),
        }
    }

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.review.id.clone();
        self.error = None;
        self.act_or(
            "apply",
            move |api| api.apply_fixes(&id),
            |this, review, window, cx| {
                close_dialog(window, cx);
                toast::ok("The commit waits for an approval on its execution", window, cx);
                this.query.update(cx, |query, cx| query.put(review, cx));
                touch([Family::Executions, Family::Approvals], cx);
            },
            |this, error, _, _| this.error = Some(error.to_string().into()),
            window,
            cx,
        );
    }
}

impl Render for Apply {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let fixes: Vec<&Finding> = self.review.findings.iter().filter(|f| is_ready(f)).collect();
        let branch = if self.branch.is_empty() {
            "the pull request's branch"
        } else {
            &self.branch
        };
        let what = format!(
            "One commit on {branch}, on top of {}, with these {}. It is an execution, and the commit waits for an approval.",
            words::sha(&self.review.head_sha),
            if fixes.len() == 1 { "lines" } else { "changes" },
        );
        let how = "Nothing is force-pushed: if the branch moved since this review, the run stops and changes nothing. \
                   Where two fixes overlap, the more severe one is committed and the other stays here.";
        let dim = palette(cx).dim;
        let content = v_flex()
            .gap(theme::LG)
            .child(div().child(what))
            .child(places(&fixes, cx))
            .child(div().text_size(theme::CAPTION).text_color(dim).child(how))
            .children(self.error.clone().map(|error| note(Tone::Bad, error, None, cx)));
        dialog_body(
            content,
            [
                button("keep", "Not yet")
                    .ghost()
                    .on_click(|_, window, cx| close_dialog(window, cx))
                    .into_any_element(),
                primary("apply", "Apply")
                    .loading(self.work.is("apply"))
                    .on_click(cx.listener(|this, _, window, cx| this.send(window, cx)))
                    .into_any_element(),
            ],
        )
    }
}
