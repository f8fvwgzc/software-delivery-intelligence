//! The steps under each other on a line, in the order they run. What needs somebody, runs or failed
//! is open; a click opens and closes the others.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, relative,
};
use gpui_component::{h_flex, v_flex};
use sdi_client::models::{
    Approval, Execution, ExecutionEvent, PolicyDecision, RiskLevel, Role, Step, StepStatus, humanize,
};
use sdi_ui::parts::{Facts, Off as _, Tag, Tone, button, dot, ghost, mono, primary};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{needs, words};

use super::log::{Show, tone};
use super::{ExecutionView, Tab, failure};
use crate::approvals::{approve, ask_to_reject, risk_tone};
use crate::states;

/// Lines of a step that are shown in it; the log has all of them.
const LINES: usize = 6;

/// Open without a click: what somebody came to see.
fn opens_itself(status: StepStatus) -> bool {
    matches!(
        status,
        StepStatus::WaitingApproval | StepStatus::Running | StepStatus::Verifying | StepStatus::Failed
    )
}

/// What the policy says about a step.
fn policy(step: &Step) -> Option<&'static str> {
    Some(match step.policy_decision {
        PolicyDecision::Auto => "Runs by itself",
        PolicyDecision::Approval => "Asks for an approval",
        PolicyDecision::Required => "Always asks for an approval",
        PolicyDecision::Blocked => "Not allowed",
        PolicyDecision::Unspecified | PolicyDecision::Unrecognized => return None,
    })
}

/// The word at the right of a step: how long it took, or why it is not simply done.
fn aside(step: &Step) -> Option<(String, Tone)> {
    let (word, tone, _) = states::step_look(step.status);
    match step.status {
        StepStatus::Succeeded => step
            .started_at
            .zip(step.finished_at)
            .map(|(from, to)| (words::took(from, Some(to)), Tone::Quiet)),
        StepStatus::Pending | StepStatus::Ready => match step.policy_decision {
            PolicyDecision::Approval | PolicyDecision::Required => {
                Some(("Will ask for an approval".into(), Tone::Quiet))
            }
            PolicyDecision::Blocked => Some(("Not allowed by the policy".into(), Tone::Bad)),
            _ => None,
        },
        _ => Some((word.to_owned(), tone)),
    }
}

/// The last lines a step wrote, and how many there are.
fn last_lines<'a>(
    events: &'a [ExecutionEvent],
    step: &str,
    most: usize,
) -> (Vec<(&'a ExecutionEvent, &'a str)>, usize) {
    let of_step = events.iter().filter(|e| e.step_key.as_deref() == Some(step));
    let lines: Vec<_> = of_step
        .flat_map(|event| event.message.trim_end().lines().map(move |line| (event, line)))
        .collect();
    let all = lines.len();
    (lines.into_iter().skip(all.saturating_sub(most)).collect(), all)
}

impl ExecutionView {
    fn is_open(&self, step: &Step) -> bool {
        opens_itself(step.status) != self.turned.contains(&step.key)
    }

    pub(super) fn timeline(&self, execution: &Execution, cx: &mut Context<Self>) -> AnyElement {
        let mut steps: Vec<&Step> = execution.steps.iter().collect();
        steps.sort_by_key(|step| step.position);
        let count = steps.len();
        let rows = steps.into_iter().enumerate().map(|(ix, step)| {
            let content = self.is_open(step).then(|| self.inside(execution, step, cx));
            self.node(step, content, (ix > 0, ix + 1 < count), cx)
        });
        v_flex().w_full().children(rows.collect::<Vec<_>>()).into_any_element()
    }

    /// One step: its place on the line, its title, and what is in it. `line` says whether the line
    /// goes on above and below.
    fn node(&self, step: &Step, content: Option<AnyElement>, line: (bool, bool), cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let (_, tone, busy) = states::step_look(step.status);
        let id = SharedString::from(format!("step-{}", step.key));
        let ahead = matches!(
            step.status,
            StepStatus::Pending | StepStatus::Ready | StepStatus::Blocked
        ) || matches!(step.status, StepStatus::Skipped | StepStatus::Cancelled);
        let rail = |shown: bool| div().w(gpui::px(1.)).when(shown, |s| s.bg(p.hairline));
        let mark = v_flex()
            .flex_none()
            .w(dp(22.))
            .items_center()
            .child(rail(line.0).h(dp(11.)))
            .child(div().py(dp(3.)).child(dot(id.clone(), tone, busy, &p)))
            .child(rail(line.1).flex_1());
        let aside = aside(step).map(|(words, tone)| {
            div()
                .flex_none()
                .text_size(theme::CAPTION)
                .font_features(theme::tabular())
                .text_color(if tone == Tone::Quiet { p.dim } else { tone.color(&p) })
                .child(words)
        });
        let open = content.is_some();
        let key = step.key.clone();
        let head = h_flex()
            .id(id)
            .w_full()
            .h(theme::ROW_HEIGHT)
            .px(theme::SM)
            .gap(theme::MD)
            .rounded(theme::RADIUS_ROW)
            .cursor_pointer()
            .hover(|s| s.bg(p.hover))
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.turned.remove(&key) {
                    this.turned.insert(key.clone());
                }
                cx.notify();
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(theme::BODY)
                    .text_color(if ahead && !open { p.dim } else { p.ink })
                    .when(open, |s| s.font_weight(FontWeight::MEDIUM))
                    .child(step.title.clone()),
            )
            .children(aside);
        h_flex()
            .w_full()
            .items_stretch()
            .child(mark)
            .child(v_flex().flex_1().min_w_0().child(head).children(
                content.map(|content| div().w_full().px(theme::SM).pt(theme::XS).pb(theme::XL).child(content)),
            ))
            .into_any_element()
    }

    /// What is known about a step, and what somebody can do about it.
    fn inside(&self, execution: &Execution, step: &Step, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let failure = execution.failure.as_ref().filter(|f| f.step_key == step.key);
        let panel = self.failure.clone().filter(|_| failure.is_some());
        let over = panel.is_none().then_some(failure).flatten();
        v_flex()
            .w_full()
            .gap(theme::MD)
            .text_size(theme::BODY)
            .when(step.description != step.title && !step.description.is_empty(), |s| {
                s.child(
                    div()
                        .max_w(theme::READING_WIDTH)
                        .line_height(relative(1.5))
                        .text_color(p.dim)
                        .child(step.description.clone()),
                )
            })
            .when(step.status == StepStatus::WaitingApproval, |s| {
                s.child(self.decision(execution, step, cx))
            })
            .children(panel)
            .children(over.map(|f| failure::cause(f, cx)))
            .children(self.details(execution, step, cx))
            .into_any_element()
    }

    /// The rules and the lines of a step. What runs shows its lines and what failed its ways out;
    /// the rest of it is there after a click.
    fn details(&self, execution: &Execution, step: &Step, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let failed = step.status == StepStatus::Failed;
        let running = matches!(step.status, StepStatus::Running | StepStatus::Verifying);
        let all = !(failed || running) || self.detailed.contains(&step.key);
        let mut parts = Vec::new();
        if !failed || all {
            parts.extend(self.lines(step, cx));
        }
        if all {
            parts.insert(0, facts(execution, step, cx));
        } else {
            let key = step.key.clone();
            let id = SharedString::from(format!("details-{key}"));
            let more = ghost(id, "Details of the step").on_click(cx.listener(move |this, _, _, cx| {
                this.detailed.insert(key.clone());
                cx.notify();
            }));
            parts.push(h_flex().ml(dp(-10.)).child(more).into_any_element());
        }
        parts
    }

    /// Why the step waits, with the two answers.
    fn decision(&self, execution: &Execution, step: &Step, cx: &mut Context<Self>) -> AnyElement {
        let waiting = self.approvals.read(cx).value().cloned();
        let mine = |a: &&Approval| {
            let by_id = step.approval_id.as_ref() == Some(&a.id);
            by_id || (a.execution_id == execution.id && a.step_key == step.key)
        };
        let Some(approval) = waiting.as_ref().and_then(|all| all.iter().find(mine)).cloned() else {
            return div().child("This step waits for an approval.").into_any_element();
        };
        let off = needs(Role::Approver, cx);
        let loading = self.work.is(&format!("approve-{}", approval.id));
        let (yes, no) = (approval.clone(), approval.clone());
        let approve = primary("approve", "Approve")
            .loading(loading)
            .on_click(cx.listener(move |this, _, window, cx| approve(this, yes.clone(), window, cx)))
            .off(off.clone());
        let reject = button("reject", "Reject")
            .on_click(move |_, window, cx| ask_to_reject(no.clone(), window, cx))
            .off(off);
        v_flex()
            .w_full()
            .items_start()
            .gap(theme::MD)
            .child(
                h_flex()
                    .flex_wrap()
                    .gap(theme::SM)
                    .child(div().min_w_0().child(approval.reason.clone()))
                    .child(Tag::new(format!("{} risk", approval.risk.label())).tone(risk_tone(approval.risk))),
            )
            .child(h_flex().gap(theme::SM).child(reject).child(approve))
            .into_any_element()
    }

    /// The end of what the step wrote.
    fn lines(&self, step: &Step, cx: &mut Context<Self>) -> Option<AnyElement> {
        let p = palette(cx);
        let events = self.events.clone();
        let events = &events.read(cx).list;
        let (lines, all) = last_lines(events, &step.key, LINES);
        if lines.is_empty() {
            return None;
        }
        let rows: Vec<AnyElement> = lines
            .into_iter()
            .map(|(event, line)| {
                let color = match tone(event.r#type) {
                    Tone::Quiet => p.dim,
                    tone => tone.color(&p),
                };
                h_flex()
                    .w_full()
                    .gap(theme::MD)
                    .child(
                        div()
                            .flex_none()
                            .w(dp(56.))
                            .font_features(theme::tabular())
                            .text_color(p.dim)
                            .child(words::clock(event.at)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_family(theme::mono(cx))
                            .text_color(color)
                            .child(line.to_owned()),
                    )
                    .into_any_element()
            })
            .collect();
        let key = step.key.clone();
        let more = (all > LINES).then(|| {
            let id = SharedString::from(format!("log-{}", step.key));
            div()
                .ml(dp(-10.))
                .child(
                    ghost(id, format!("All {all} lines")).on_click(cx.listener(move |this, _, _, cx| {
                        this.tab = Tab::Log;
                        this.filter_log(Some(key.clone()), Show::Everything, cx);
                    })),
                )
        });
        let list = v_flex()
            .w_full()
            .text_size(theme::CAPTION)
            .line_height(relative(1.6))
            .children(rows);
        Some(
            v_flex()
                .w_full()
                .items_start()
                .gap(theme::XS)
                .child(list)
                .children(more)
                .into_any_element(),
        )
    }
}

/// What a step does and under which rules.
fn facts(execution: &Execution, step: &Step, cx: &App) -> AnyElement {
    let title = |key: &String| {
        let other = execution.steps.iter().find(|s| s.key == *key);
        other.map_or_else(|| key.clone(), |s| s.title.clone())
    };
    let mut facts = Facts::new().label_width(dp(120.));
    facts = facts.fact("Action", mono(step.action_type.clone(), cx));
    for (name, value) in &step.params {
        facts = facts.fact(humanize(name), mono(value.clone(), cx));
    }
    // An open question says both already.
    if step.status != StepStatus::WaitingApproval {
        if let Some(policy) = policy(step) {
            facts = facts.text("Policy", policy);
        }
        if matches!(step.risk, RiskLevel::High | RiskLevel::Medium | RiskLevel::Blocked) {
            facts = facts.fact("Risk", Tag::new(step.risk.label()).tone(risk_tone(step.risk)));
        }
    }
    if !step.required_permissions.is_empty() {
        facts = facts.fact("Needs", mono(step.required_permissions.join(", "), cx));
    }
    if !step.depends_on.is_empty() {
        let after: Vec<String> = step.depends_on.iter().map(title).collect();
        facts = facts.text("After", after.join(", "));
    }
    if step.adapter != execution.adapter {
        facts = facts.text("Runs with", states::runtime(&step.adapter));
    }
    if step.attempts > 1 {
        facts = facts.text("Attempts", words::number(step.attempts));
    }
    if step.checkpointed {
        let kept = if execution.last_checkpoint.as_ref() == Some(&step.key) {
            "Yes. The execution would go on from here"
        } else {
            "Yes"
        };
        facts = facts.text("Verified", kept);
    } else if !step.verification.is_empty() {
        facts = facts.text("Verified by", &step.verification);
    }
    if !step.output.trim().is_empty() {
        facts = facts.fact("Result", mono(step.output.trim().to_owned(), cx));
    }
    facts.into_any_element()
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, TimeDelta};

    use super::*;

    #[test]
    fn a_step_says_how_long_it_took_or_why_it_is_not_done() {
        let step = |status, policy_decision| Step {
            status,
            policy_decision,
            started_at: Some(DateTime::default()),
            finished_at: Some(DateTime::default() + TimeDelta::seconds(72)),
            ..Default::default()
        };
        let words = |status, policy| aside(&step(status, policy)).map(|(words, _)| words);
        use PolicyDecision::*;
        assert_eq!(words(StepStatus::Succeeded, Auto).as_deref(), Some("1 m 12 s"));
        assert_eq!(words(StepStatus::Pending, Auto), None);
        assert_eq!(
            words(StepStatus::Pending, Approval).as_deref(),
            Some("Will ask for an approval")
        );
        assert_eq!(
            words(StepStatus::Ready, Blocked).as_deref(),
            Some("Not allowed by the policy")
        );
        assert_eq!(words(StepStatus::Failed, Auto).as_deref(), Some("Failed"));
    }

    #[test]
    fn the_last_lines_of_a_step_are_taken_from_its_events_only() {
        let event = |step: &str, message: &str| ExecutionEvent {
            step_key: Some(step.into()),
            message: message.into(),
            ..Default::default()
        };
        let events = [event("a", "1\n2\n3\n"), event("b", "x"), event("a", "4")];
        let (lines, all) = last_lines(&events, "a", 2);
        let words: Vec<&str> = lines.iter().map(|(_, line)| *line).collect();
        assert_eq!((words, all), (vec!["3", "4"], 4));
        assert_eq!(last_lines(&events, "c", 2).1, 0);
    }
}
