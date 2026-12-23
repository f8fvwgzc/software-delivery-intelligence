//! The words that go with a decision: why a finding does not apply, or what to add to its comment.

use gpui::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString, Styled as _, Subscription,
    Window, div,
};
use gpui_component::button::ButtonVariants as _;
use gpui_component::input::{InputEvent, InputState};
use gpui_component::v_flex;
use sdi_client::models::{DecideFindingRequest, Finding, FindingDecision};
use sdi_ui::parts::{Field, button, close_dialog, dialog_body, primary, text_input};
use sdi_ui::theme;
use sdi_ui::{Work, Working};

use super::ReviewView;

pub struct Note {
    finding: Finding,
    decision: FindingDecision,
    page: Entity<ReviewView>,
    note: Entity<InputState>,
    error: Option<SharedString>,
    work: Work,
    _enter: Subscription,
}

impl Working for Note {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

impl Note {
    pub fn new(
        finding: Finding,
        decision: FindingDecision,
        page: Entity<ReviewView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // The words of another decision do not fit this one.
        let before = finding.decision_note.clone().filter(|_| finding.decision == decision);
        let note = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(match decision {
                    FindingDecision::Dismissed => "Why it does not apply here",
                    _ => "What the author should know",
                })
                .default_value(before.unwrap_or_default())
        });
        note.update(cx, |note, cx| note.focus(window, cx));
        let enter = cx.subscribe_in(&note, window, |this, _, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.send(window, cx);
            }
        });
        Self {
            finding,
            decision,
            page,
            note,
            error: None,
            work: Work::default(),
            _enter: enter,
        }
    }

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let note = Some(self.note.read(cx).value().trim().to_owned()).filter(|n| !n.is_empty());
        let (id, body) = (
            self.finding.id.clone(),
            DecideFindingRequest {
                decision: self.decision,
                note,
            },
        );
        self.error = None;
        self.act_or(
            "decide",
            move |api| api.decide_finding(&id, &body),
            |this, finding, window, cx| {
                close_dialog(window, cx);
                this.page.update(cx, |page, cx| page.decided(finding, cx));
            },
            |this, error, _, _| this.error = Some(error.to_string().into()),
            window,
            cx,
        );
    }
}

impl Render for Note {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = &self.finding.title;
        let (words, label, verb) = match self.decision {
            FindingDecision::Dismissed => (
                format!(
                    "“{title}” is not posted to GitHub. SDI remembers it: a rule that is dismissed again and again gets quieter in this project."
                ),
                "Reason",
                "Dismiss",
            ),
            _ => (
                format!("It is posted to GitHub with the comment on “{title}”."),
                "Note",
                "Save",
            ),
        };
        let content = v_flex().gap(theme::LG).child(div().child(words)).child(
            Field::new(label, text_input(&self.note))
                .optional()
                .error(self.error.clone()),
        );
        dialog_body(
            content,
            [
                button("keep", "Cancel")
                    .ghost()
                    .on_click(|_, window, cx| close_dialog(window, cx))
                    .into_any_element(),
                primary("decide", verb)
                    .loading(self.work.is("decide"))
                    .on_click(cx.listener(|this, _, window, cx| this.send(window, cx)))
                    .into_any_element(),
            ],
        )
    }
}
