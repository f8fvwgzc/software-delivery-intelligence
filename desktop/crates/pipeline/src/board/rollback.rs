//! Puts an earlier release back into a stage. It always asks: a rollback changes what is running.

use chrono::{DateTime, Utc};
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Subscription, Window, div,
};
use gpui_component::button::ButtonVariants as _;
use gpui_component::input::TextareaState;
use gpui_component::{WindowExt as _, v_flex};
use sdi_client::models::{DeploymentRun, DeploymentRunStatus, PipelineStage, RollbackRequest};
use sdi_ui::parts::{Field, Off as _, Pick, button, choice, close_dialog, danger, dialog_body, open_dialog, text_area};
use sdi_ui::theme::{self, dp};
use sdi_ui::{Query, Route, Work, Working, go, words};

use super::promote::started;
use crate::fetch;

/// The server takes no longer reason.
const REASON: usize = 500;

pub fn open(project: &SharedString, stage: &PipelineStage, window: &mut Window, cx: &mut App) {
    let title = format!("Roll back {}?", stage.environment.name);
    let (project, stage) = (project.clone(), stage.clone());
    let view = cx.new(|cx| Rollback::new(&project, stage, window, cx));
    open_dialog(title, dp(440.), view, window, cx);
}

/// A release that ran well in the stage before.
#[derive(Debug, Clone, PartialEq)]
struct Target {
    release_id: String,
    version: String,
    ran: DateTime<Utc>,
}

/// Where a stage can go back to, given its runs from new to old. The server takes only a release that
/// ran well there, and by itself the last of them that is not the one of the latest run: that one is
/// first. After a deploy that failed it is the release that ran before, which may still be there.
fn targets(runs: &[DeploymentRun], current: Option<&str>) -> Vec<Target> {
    let latest = runs.first().map(|run| run.release_id.as_str());
    let mut targets: Vec<Target> = Vec::new();
    for run in runs.iter().filter(|r| r.status == DeploymentRunStatus::Succeeded) {
        let is_known = targets.iter().any(|t| t.release_id == run.release_id);
        let is_here = Some(run.release_id.as_str()) == current && !targets.is_empty();
        if is_known || is_here || Some(run.release_id.as_str()) == latest {
            continue;
        }
        targets.push(Target {
            release_id: run.release_id.clone(),
            version: run.release_version.clone(),
            ran: run.finished_at.unwrap_or(run.created_at),
        });
    }
    targets
}

struct Rollback {
    stage: PipelineStage,
    runs: Entity<Query<Vec<DeploymentRun>>>,
    /// `None` is the first of the targets.
    to: Option<Target>,
    reason: Entity<TextareaState>,
    error: Option<SharedString>,
    work: Work,
    _subscriptions: Vec<Subscription>,
}

impl Working for Rollback {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

impl Rollback {
    fn new(project: &SharedString, stage: PipelineStage, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let runs = Query::new(fetch::runs_of(project, &stage.environment.id, fetch::PAGE), cx);
        let reason = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(3)
                .placeholder("What is wrong with the release that runs")
        });
        let subscriptions = vec![cx.observe(&runs, |_, _, cx| cx.notify())];
        Self {
            stage,
            runs,
            to: None,
            reason,
            error: None,
            work: Work::default(),
            _subscriptions: subscriptions,
        }
    }

    /// `None` until the runs are here.
    fn targets(&self, cx: &App) -> Option<Vec<Target>> {
        let current = self.stage.current.as_ref().map(|r| r.id.as_str());
        Some(targets(self.runs.read(cx).value()?, current))
    }

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let reason: String = self.reason.read(cx).value().trim().chars().take(REASON).collect();
        let id = self.stage.environment.id.clone();
        // What was on the screen is what is asked for, also when somebody else deploys meanwhile.
        let to = self.to.clone().or_else(|| self.targets(cx)?.into_iter().next());
        let body = RollbackRequest {
            reason: Some(reason).filter(|r| !r.is_empty()),
            release_id: to.map(|t| t.release_id),
        };
        self.act_or(
            "rollback",
            move |api| api.rollback(&id, &body),
            |_, run: DeploymentRun, window, cx| {
                started(cx);
                close_dialog(window, cx);
                window.close_sheet(cx);
                go(Route::execution(run.execution_id), cx);
            },
            |this, error, _, _| this.error = Some(error.to_string().into()),
            window,
            cx,
        );
    }

    fn choice(&self, targets: &[Target], cx: &mut Context<Self>) -> AnyElement {
        let Some(chosen) = self.to.as_ref().or(targets.first()) else {
            return choice("release", "The last one that ran well", Vec::new(), true);
        };
        let picks = targets
            .iter()
            .map(|target| {
                let (view, to) = (cx.entity(), target.clone());
                Pick::new(
                    format!("{}, ran {}", target.version, words::ago(target.ran)),
                    move |_, cx| {
                        view.update(cx, |this, cx| {
                            (this.to, this.error) = (Some(to.clone()), None);
                            cx.notify();
                        });
                    },
                )
                .chosen(target == chosen)
            })
            .collect();
        choice("release", chosen.version.clone(), picks, false)
    }
}

impl Render for Rollback {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let targets = self.targets(cx);
        let none = targets.as_ref().is_some_and(Vec::is_empty);
        let off = none.then(|| "No earlier release ran well here.".into());
        let now = match &self.stage.current {
            Some(release) => format!("{} runs there now. ", release.version),
            None => String::new(),
        };
        let content = v_flex()
            .gap(theme::LG)
            .child(div().child(format!(
                "{now}The run waits for an approval, then checks the image, deploys it and checks its health."
            )))
            .child(
                Field::new("Go back to", self.choice(&targets.unwrap_or_default(), cx)).hint(if none {
                    "No earlier release ran well here. Promote one instead."
                } else {
                    "Only releases that ran well here before."
                }),
            )
            .child(
                Field::new("Reason", text_area(&self.reason))
                    .optional()
                    .hint("The approver reads it, and it stays with the run.")
                    .error(self.error.clone()),
            );
        dialog_body(
            content,
            [
                button("keep", "Keep it running")
                    .ghost()
                    .on_click(|_, window, cx| close_dialog(window, cx))
                    .into_any_element(),
                danger("rollback", "Roll back")
                    .loading(self.work.is("rollback"))
                    .on_click(cx.listener(|this, _, window, cx| this.send(window, cx)))
                    .off(off),
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(release: &str, good: bool) -> DeploymentRun {
        DeploymentRun {
            release_id: release.into(),
            release_version: release.into(),
            status: if good {
                DeploymentRunStatus::Succeeded
            } else {
                DeploymentRunStatus::Failed
            },
            ..Default::default()
        }
    }

    fn ids(runs: &[DeploymentRun], current: &str) -> Vec<String> {
        targets(runs, Some(current)).into_iter().map(|t| t.release_id).collect()
    }

    #[test]
    fn a_stage_goes_back_to_what_ran_well_there() {
        let runs = [
            run("r3", true),
            run("r2", false),
            run("r1", true),
            run("r3", true),
            run("r0", true),
        ];
        assert_eq!(ids(&runs, "r3"), ["r1", "r0"]);
    }

    #[test]
    fn after_a_failed_deploy_the_one_before_is_first() {
        let runs = [run("r2", false), run("r1", true), run("r0", true)];
        assert_eq!(ids(&runs, "r1"), ["r1", "r0"]);
        assert!(ids(&[run("r1", true)], "r1").is_empty());
    }
}
