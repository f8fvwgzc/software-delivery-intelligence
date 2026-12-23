//! A step failed and the execution waits: what went wrong, and the ways to go on.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, relative,
};
use gpui_component::input::TextareaState;
use gpui_component::{h_flex, v_flex};
use sdi_client::models::{Execution, Failure, RemediationOption, ResolveFailureRequest};
use sdi_ui::parts::{Facts, Off as _, Tag, Tone, button, ghost, mono, note, primary, text_area};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{Family, Work, Working, needs, toast, touch, words};

use super::dialogs;
use crate::states;
use crate::ways::{Way, ways};

pub struct FailurePanel {
    execution: Execution,
    pub failure: Failure,
    /// Place in the options; one past them is an instruction of one's own.
    chosen: usize,
    instruction: Entity<TextareaState>,
    raw: bool,
    error: Option<SharedString>,
    work: Work,
    _subscription: Subscription,
}

impl Working for FailurePanel {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

/// The way that is chosen before somebody chooses: the recommended one, else the first.
fn preset(options: &[RemediationOption]) -> usize {
    options.iter().position(|option| option.recommended).unwrap_or(0)
}

impl FailurePanel {
    pub fn new(execution: &Execution, failure: &Failure, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let instruction = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(2)
                .placeholder("Use a smaller size in the same region")
        });
        let subscription = cx.observe(&instruction, |_, _, cx| cx.notify());
        Self {
            chosen: preset(&failure.options),
            execution: execution.clone(),
            failure: failure.clone(),
            instruction,
            raw: false,
            error: None,
            work: Work::default(),
            _subscription: subscription,
        }
    }

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.error = None;
        let body = match self.failure.options.get(self.chosen) {
            Some(option) => ResolveFailureRequest {
                option_id: Some(option.id.clone()),
                ..Default::default()
            },
            None => ResolveFailureRequest {
                instruction: Some(self.instruction.read(cx).value().trim().to_owned()),
                ..Default::default()
            },
        };
        let id = self.execution.id.clone();
        self.act_or(
            "continue",
            move |api| api.resolve_failure(&id, &body),
            |_, execution, window, cx| {
                touch([Family::Executions, Family::Approvals], cx);
                // One of the ways can be to give up.
                let words = if states::is_over(execution.status) {
                    "The execution is over."
                } else {
                    "It goes on from the last step that was verified."
                };
                toast::ok(words, window, cx);
            },
            |this, error, _, _| this.error = Some(error.to_string().into()),
            window,
            cx,
        );
    }

    fn choices(&self, cx: &mut Context<Self>) -> AnyElement {
        let options = self.failure.options.iter().map(|option| {
            let text = match option.effect.trim() {
                "" => option.description.clone(),
                effect => format!("{} {effect}", option.description.trim_end()),
            };
            Way::new(option.label.clone(), text).recommended(option.recommended)
        });
        let own = self.failure.options.len();
        let field = (self.chosen == own).then(|| text_area(&self.instruction).into_any_element());
        let own = Way::new("Something else", "Say in your words what the plan should change").more(field);
        let view = cx.entity().downgrade();
        let pick = move |ix: usize, _: &mut Window, cx: &mut App| {
            view.update(cx, |this, cx| {
                this.chosen = ix;
                cx.notify();
            })
            .ok();
        };
        ways("ways", options.chain([own]), Some(self.chosen), pick, cx)
    }
}

/// What went wrong, also for an execution that is over.
pub fn cause(failure: &Failure, cx: &App) -> AnyElement {
    let p = palette(cx);
    v_flex()
        .w_full()
        .gap(theme::XS)
        .line_height(relative(1.5))
        .child(
            h_flex()
                .flex_wrap()
                .gap(theme::SM)
                .child(div().min_w_0().text_color(p.ink).child(failure.message.clone()))
                .child(Tag::new(states::failure_code(&failure.code)).tone(Tone::Bad)),
        )
        .when(!failure.diagnosis.is_empty(), |s| {
            s.child(div().text_color(p.dim).child(failure.diagnosis.clone()))
        })
        .into_any_element()
}

impl Render for FailurePanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let title = |key: &String| {
            let step = self.execution.steps.iter().find(|step| step.key == *key);
            step.map_or_else(|| key.clone(), |step| step.title.clone())
        };
        let missing = &self.failure.missing_permissions;
        let blocked = &self.failure.blocked_steps;
        let mut facts = Facts::new().label_width(dp(120.));
        let mut some = false;
        if !missing.is_empty() {
            facts = facts.fact("Missing permission", mono(missing.join(", "), cx));
            some = true;
        }
        if !blocked.is_empty() {
            let titles: Vec<String> = blocked.iter().map(title).collect();
            facts = facts.text("Waits for it", titles.join(", "));
            some = true;
        }
        let output = self.failure.raw_output.trim_end();
        let raw = (!output.is_empty()).then(|| {
            let lines = words::counted(output.lines().count(), "line");
            let words = if self.raw {
                "Hide the output".to_owned()
            } else {
                format!("Show the output, {lines}")
            };
            let toggle = ghost("raw", words).on_click(cx.listener(|this, _, _, cx| {
                this.raw = !this.raw;
                cx.notify();
            }));
            v_flex()
                .w_full()
                .items_start()
                .gap(theme::SM)
                .child(div().ml(dp(-10.)).child(toggle))
                .when(self.raw, |s| {
                    s.child(
                        div()
                            .id("output")
                            .w_full()
                            .max_h(dp(220.))
                            .overflow_y_scroll()
                            .child(mono(output.to_owned(), cx).line_height(relative(1.6))),
                    )
                })
        });
        let off = needs(states::role_for(&self.execution.adapter), cx);
        let own = self.chosen >= self.failure.options.len();
        let silent = own && self.instruction.read(cx).value().trim().is_empty();
        let go_on = primary("continue", "Continue")
            .loading(self.work.is("continue"))
            .on_click(cx.listener(|this, _, window, cx| this.send(window, cx)))
            .off(
                off.clone()
                    .or_else(|| silent.then(|| "Say first what should change".into())),
            );
        let stop = button("stop", "Stop here…")
            .on_click(cx.listener(|this, _, window, cx| dialogs::ask_to_cancel(&this.execution, true, window, cx)))
            .off(off);
        v_flex()
            .w_full()
            .max_w(theme::READING_WIDTH)
            .gap(theme::MD)
            .child(cause(&self.failure, cx))
            .when(some, |s| s.child(facts))
            .children(raw)
            .child(
                v_flex()
                    .w_full()
                    .gap(theme::XS)
                    .child(
                        div()
                            .text_size(theme::CAPTION)
                            .text_color(p.dim)
                            .child("How should it go on?"),
                    )
                    .child(self.choices(cx)),
            )
            .children(self.error.clone().map(|error| note(Tone::Bad, error, None, cx)))
            .child(h_flex().gap(theme::SM).child(stop).child(go_on))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_recommended_way_is_chosen_first() {
        let option = |recommended| RemediationOption {
            recommended,
            ..Default::default()
        };
        assert_eq!(preset(&[option(false), option(true)]), 1);
        assert_eq!(preset(&[option(false), option(false)]), 0);
        // Without options only an instruction is left, which stands at place 0 then.
        assert_eq!(preset(&[]), 0);
    }
}
