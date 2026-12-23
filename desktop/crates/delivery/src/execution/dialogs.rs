//! Starting and cancelling an execution.

use gpui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString, Styled as _, Window,
    div,
};
use gpui_component::button::ButtonVariants as _;
use gpui_component::input::TextareaState;
use gpui_component::{h_flex, v_flex};
use sdi_client::models::{CancelExecutionRequest, Execution, FaultInjection, StartExecutionRequest, Step};
use sdi_ui::parts::{
    Field, Pick, Tone, button, choice, close_dialog, danger, dialog_body, note, open_dialog, primary, switch_row,
    text_area,
};
use sdi_ui::theme::{self, dp};
use sdi_ui::{Family, Work, Working, toast, touch};

use crate::states;

/// What a step can fail with (CONTRACT.md §5.5).
const CODES: [&str; 10] = [
    "PERMISSION_DENIED",
    "POLICY_BLOCKED",
    "SKU_UNAVAILABLE",
    "QUOTA_EXCEEDED",
    "TIMEOUT",
    "HEALTH_CHECK_FAILED",
    "BUILD_FAILED",
    "TESTS_FAILED",
    "DEPENDENCY_CONFLICT",
    "UNKNOWN",
];

struct Start {
    execution: Execution,
    /// A rehearsal can let a step fail, to see what happens then.
    fails: bool,
    step: Option<Step>,
    code: &'static str,
    error: Option<SharedString>,
    work: Work,
}

impl Working for Start {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

pub fn ask_to_start(execution: Execution, window: &mut Window, cx: &mut App) {
    let title = format!("Start “{}”?", execution.title);
    let step = execution.steps.iter().max_by_key(|step| step.position).cloned();
    let view = cx.new(|_| Start {
        execution,
        fails: false,
        step,
        code: CODES[0],
        error: None,
        work: Work::default(),
    });
    open_dialog(title, dp(440.), view, window, cx);
}

impl Start {
    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.error = None;
        let step = self.step.as_ref().filter(|_| self.fails);
        let fault = step.map(|step| FaultInjection {
            code: self.code.to_owned(),
            step_key: step.key.clone(),
        });
        let id = self.execution.id.clone();
        self.act_or(
            "start",
            move |api| api.start_execution(&id, &StartExecutionRequest { fault }),
            |_, _, window, cx| {
                close_dialog(window, cx);
                touch([Family::Executions, Family::Approvals], cx);
                toast::ok("Started", window, cx);
            },
            |this, error, _, _| this.error = Some(error.to_string().into()),
            window,
            cx,
        );
    }

    /// The step that fails, and with what.
    fn fault(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let view = cx.entity().downgrade();
        let chosen = self.step.as_ref();
        let steps = self.execution.steps.iter().map(|step| {
            let (view, picked) = (view.clone(), step.clone());
            Pick::new(step.title.clone(), move |_, cx| {
                let picked = picked.clone();
                view.update(cx, |this, cx| {
                    this.step = Some(picked);
                    cx.notify();
                })
                .ok();
            })
            .chosen(chosen.is_some_and(|c| c.key == step.key))
        });
        let codes = CODES.map(|code| {
            let view = view.clone();
            Pick::new(states::failure_code(code), move |_, cx| {
                view.update(cx, |this, cx| {
                    this.code = code;
                    cx.notify();
                })
                .ok();
            })
            .chosen(code == self.code)
        });
        let step = chosen.map_or("Choose a step".into(), |step| step.title.clone());
        let code = states::failure_code(self.code);
        let half = |field: Field| div().flex_1().min_w_0().child(field);
        h_flex()
            .w_full()
            .items_start()
            .gap(theme::LG)
            .child(half(Field::new("Step", choice("step", step, steps.collect(), false))))
            .child(half(Field::new("With", choice("code", code, codes.into(), false))))
    }
}

impl Render for Start {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rehearsal = self.execution.adapter == states::DRY_RUN;
        let view = cx.entity().downgrade();
        let fails = (rehearsal && !self.execution.steps.is_empty()).then(|| {
            switch_row(
                "fails",
                "Let a step fail",
                "To see how the execution pauses and recovers",
                self.fails,
                false,
                move |on, _, cx| {
                    view.update(cx, |this, cx| {
                        this.fails = on;
                        cx.notify();
                    })
                    .ok();
                },
                cx,
            )
        });
        let content = v_flex()
            .gap(theme::LG)
            .child(div().child(
                "The policy is checked first. Steps that need an approval wait for it; the others run one at a time.",
            ))
            .children(fails)
            .children(self.fails.then(|| self.fault(cx)))
            .children(self.error.clone().map(|error| note(Tone::Bad, error, None, cx)));
        dialog_body(
            content,
            [
                button("close", "Not now")
                    .ghost()
                    .on_click(|_, window, cx| close_dialog(window, cx))
                    .into_any_element(),
                primary("start", "Start")
                    .loading(self.work.is("start"))
                    .on_click(cx.listener(|this, _, window, cx| this.send(window, cx)))
                    .into_any_element(),
            ],
        )
    }
}

struct Cancel {
    execution: String,
    words: &'static str,
    /// What is written down when nobody says why.
    default: &'static str,
    reason: Entity<TextareaState>,
    error: Option<SharedString>,
    work: Work,
}

impl Working for Cancel {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

/// `after_failure`: there is nothing left to stop but to give up on what failed.
pub fn ask_to_cancel(execution: &Execution, after_failure: bool, window: &mut Window, cx: &mut App) {
    let (id, number) = (execution.id.clone(), execution.number);
    let (words, default) = if after_failure {
        (
            "It ends as cancelled. Nothing is tried again, and the steps after the failed one do not run.",
            "Stopped after failure",
        )
    } else {
        (
            "Approvals that wait expire and no further step runs. Steps that already ran stay as they are.",
            "Cancelled by operator",
        )
    };
    let view = cx.new(|cx| Cancel {
        execution: id,
        words,
        default,
        reason: cx.new(|cx| TextareaState::new(window, cx).rows(2).placeholder(default)),
        error: None,
        work: Work::default(),
    });
    let verb = if after_failure { "Stop" } else { "Cancel" };
    open_dialog(format!("{verb} execution #{number}?"), dp(420.), view, window, cx);
}

impl Cancel {
    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.error = None;
        let reason = self.reason.read(cx).value().trim().to_owned();
        let reason = if reason.is_empty() {
            self.default.to_owned()
        } else {
            reason
        };
        let id = self.execution.clone();
        self.act_or(
            "cancel",
            move |api| api.cancel_execution(&id, &CancelExecutionRequest { reason }),
            |_, _, window, cx| {
                close_dialog(window, cx);
                touch([Family::Executions, Family::Approvals], cx);
                toast::ok("Cancelled", window, cx);
            },
            |this, error, _, _| this.error = Some(error.to_string().into()),
            window,
            cx,
        );
    }
}

impl Render for Cancel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = v_flex().gap(theme::LG).child(div().child(self.words)).child(
            Field::new("Reason", text_area(&self.reason))
                .optional()
                .error(self.error.clone()),
        );
        dialog_body(
            content,
            [
                button("keep", "Keep it")
                    .ghost()
                    .on_click(|_, window, cx| close_dialog(window, cx))
                    .into_any_element(),
                danger("cancel", "Cancel the execution")
                    .loading(self.work.is("cancel"))
                    .on_click(cx.listener(|this, _, window, cx| this.send(window, cx)))
                    .into_any_element(),
            ],
        )
    }
}
