//! One promotion or rollback in a sheet: what it did step by step, and how each step was checked.
//! Where it needs a decision it leads to its execution, which has the ways out.

use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Subscription, Window, div,
};
use gpui_component::{WindowExt as _, h_flex, v_flex};
use sdi_client::models::{DeploymentRun, DeploymentRunStatus, Execution, Failure, Step, StepStatus};
use sdi_ui::parts::{Facts, ListRow, Person, Shape, Status, Tone, button, cell, note, open_sheet, open_url, region};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{Query, Route, go, words};

use crate::fetch;
use crate::labels::{host_of, is_open, is_rollback, needs_attention, run_status, seconds, web_url};
use crate::sheet::part;

pub fn open(run: &DeploymentRun, window: &mut Window, cx: &mut App) {
    let title = if is_rollback(run) {
        format!("{} back to {}", run.environment_name, run.release_version)
    } else {
        format!("{} to {}", run.release_version, run.environment_name)
    };
    let run = run.clone();
    let view = cx.new(|cx| RunSheet::new(run, cx));
    open_sheet(title, dp(500.), view, window, cx);
}

/// What the server saw and what it makes of it, in full: the row of the step has one line only.
fn what_went_wrong(failure: &Failure) -> Option<String> {
    let mut parts: Vec<&str> = [&failure.message, &failure.diagnosis]
        .into_iter()
        .map(|text| text.trim().trim_end_matches('.'))
        .filter(|text| !text.is_empty())
        .collect();
    parts.dedup();
    (!parts.is_empty()).then(|| format!("{}.", parts.join(". ")))
}

struct RunSheet {
    /// As the list has it, until the fresh one is here.
    listed: DeploymentRun,
    fresh: Entity<Query<DeploymentRun>>,
    execution: Entity<Query<Execution>>,
    _subscriptions: Vec<Subscription>,
}

fn step_status(step: &Step) -> Status {
    use StepStatus::*;
    let (word, tone, busy) = match step.status {
        Succeeded => ("Done", Tone::Good, false),
        Running => ("Running", Tone::Accent, true),
        Verifying => ("Checking", Tone::Accent, true),
        WaitingApproval => ("Waits for approval", Tone::Warn, false),
        Failed => ("Failed", Tone::Bad, false),
        Blocked => ("Blocked", Tone::Warn, false),
        Skipped => ("Skipped", Tone::Quiet, false),
        Cancelled => ("Cancelled", Tone::Quiet, false),
        Pending | Ready | Unspecified | Unrecognized => ("Not started", Tone::Quiet, false),
    };
    Status::new(word, tone).busy(busy)
}

/// What says how a step went: what went wrong, or else how it is checked.
fn step_detail(step: &Step, execution: &Execution) -> Option<String> {
    let failure = execution.failure.as_ref().filter(|f| f.step_key == step.key);
    let said = failure.map(|f| f.message.clone()).filter(|m| !m.is_empty());
    said.or_else(|| Some(step.verification.clone()).filter(|v| !v.is_empty()))
}

impl RunSheet {
    fn new(run: DeploymentRun, cx: &mut Context<Self>) -> Self {
        let fresh = Query::new(fetch::run(&run.id), cx);
        let execution = Query::new(fetch::execution(&run.execution_id), cx);
        let subscriptions = vec![
            cx.observe(&fresh, |_, _, cx| cx.notify()),
            cx.observe(&execution, |_, _, cx| cx.notify()),
        ];
        Self {
            listed: run,
            fresh,
            execution,
            _subscriptions: subscriptions,
        }
    }

    fn head(run: &DeploymentRun) -> AnyElement {
        let id = run.execution_id.clone();
        let words = if needs_attention(run) {
            "Resolve"
        } else if run.status == DeploymentRunStatus::AwaitingApproval {
            "Review"
        } else {
            "Open execution"
        };
        let open = button("execution", words).on_click(move |_, window, cx| {
            window.close_sheet(cx);
            go(Route::execution(id.clone()), cx);
        });
        h_flex()
            .w_full()
            .gap(theme::MD)
            .child(run_status(run))
            .child(div().flex_1())
            .child(open)
            .into_any_element()
    }

    fn facts(run: &DeploymentRun, cx: &mut Context<Self>) -> AnyElement {
        let outside =
            web_url(run.external_url.as_deref()).map(|url| open_url(url.to_owned(), host_of(url).to_owned(), cx));
        let took = (!is_open(run)).then(|| cell::text(seconds(run.duration_seconds)));
        Facts::new()
            .label_width(dp(110.))
            .maybe("Started by", run.started_by.clone().map(Person::new))
            .fact("Started", cell::ago(run.created_at, cx))
            .maybe("Took", took)
            .maybe("Runs at", outside)
            .into_any_element()
    }

    fn steps(&self, cx: &mut Context<Self>) -> AnyElement {
        region(&self.execution, Shape::Rows(4), cx, |execution, cx| {
            let mut steps: Vec<&Step> = execution.steps.iter().collect();
            steps.sort_by_key(|step| step.position);
            let rows = ListRow::list(steps.iter().enumerate().map(|(ix, step)| {
                let took = step
                    .started_at
                    .zip(step.finished_at)
                    .map(|(from, to)| words::took(from, Some(to)));
                let mut row = ListRow::new(SharedString::from(format!("step-{}", step.id)), step.title.clone())
                    .first(ix == 0)
                    .trail(h_flex().w(dp(120.)).child(step_status(step)))
                    .trail(
                        h_flex()
                            .w(dp(52.))
                            .justify_end()
                            .child(cell::dim(took.unwrap_or_default(), cx)),
                    );
                if let Some(detail) = step_detail(step, execution) {
                    row = row.detail(detail);
                }
                row
            }));
            let why = execution
                .failure
                .as_ref()
                .and_then(what_went_wrong)
                .map(|why| div().px(theme::SM).child(note(Tone::Bad, why, None, cx)));
            v_flex()
                .w_full()
                .gap(theme::MD)
                .children(why)
                .child(rows)
                .into_any_element()
        })
    }
}

impl Render for RunSheet {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let fresh = self.fresh.read(cx).value().cloned();
        let run = fresh.map_or_else(|| self.listed.clone(), |run| (*run).clone());
        v_flex()
            .w_full()
            .pb(theme::XL)
            .gap(theme::XL)
            .text_size(theme::BODY)
            .text_color(palette(cx).ink)
            .child(Self::head(&run))
            .child(Self::facts(&run, cx))
            .child(part("Steps", None, self.steps(cx), cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_step_says_what_went_wrong_and_the_others_how_they_are_checked() {
        let step = |key: &str| Step {
            key: key.into(),
            verification: "the address answers 200".into(),
            ..Default::default()
        };
        let execution = Execution {
            failure: Some(Failure {
                step_key: "deploy".into(),
                message: "The rollout stopped".into(),
                ..Default::default()
            }),
            ..Default::default()
        };
        assert_eq!(step_detail(&step("deploy"), &execution).unwrap(), "The rollout stopped");
        assert_eq!(
            step_detail(&step("check"), &execution).unwrap(),
            "the address answers 200"
        );
        assert_eq!(step_detail(&Step::default(), &execution), None);
    }
    #[test]
    fn the_reason_is_said_once_and_in_full() {
        let failure = |message: &str, diagnosis: &str| Failure {
            message: message.into(),
            diagnosis: diagnosis.into(),
            ..Default::default()
        };
        assert_eq!(what_went_wrong(&failure("", "")), None);
        assert_eq!(
            what_went_wrong(&failure("It stopped", "It stopped.")).unwrap(),
            "It stopped."
        );
        assert_eq!(
            what_went_wrong(&failure("It answered 503.", "A column is missing")).unwrap(),
            "It answered 503. A column is missing."
        );
    }
}
