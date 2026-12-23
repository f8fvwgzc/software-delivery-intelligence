//! Sending a release to a stage. Every promotion is an execution with its policy and approvals; a
//! protected stage says so and asks first.

use gpui::{AnyElement, App, Context, SharedString, Styled as _, Window};
use gpui_component::WindowExt as _;
use sdi_client::models::{DeploymentRun, PipelineStage, PromoteRequest, Release, Role};
use sdi_ui::parts::{Confirm, Off as _, button, confirm, primary};
use sdi_ui::{Family, Route, Working, go, needs, toast, touch};

use crate::labels::{is_open, needs_attention};

/// What changes when a run starts: it may open an approval.
pub fn started(cx: &mut App) {
    touch([Family::Pipeline, Family::Executions, Family::Approvals], cx);
}

/// Why nothing can be sent to a stage right now.
pub fn blocked(stage: &PipelineStage) -> Option<SharedString> {
    let run = stage.last_run.as_ref().filter(|run| is_open(run))?;
    Some(if needs_attention(run) {
        "The last deployment here waits for somebody. Resolve it first.".into()
    } else {
        "A deployment here is not over yet.".into()
    })
}

pub fn key(stage: &PipelineStage) -> SharedString {
    format!("promote-{}", stage.environment.id).into()
}

/// The button that sends a stage the release that may go there next. It is the `main` one where the
/// stage stands alone; in the picture several stages have one.
pub fn promote_button<V: Working>(
    main: bool,
    stage: &PipelineStage,
    candidate: &Release,
    busy: bool,
    cx: &Context<V>,
) -> AnyElement {
    let off = needs(Role::Approver, cx).or_else(|| blocked(stage));
    let (stage, candidate) = (stage.clone(), candidate.clone());
    let make = if main { primary } else { button };
    make(key(&stage), format!("Promote {}", candidate.version))
        .max_w_full()
        .loading(busy)
        .on_click(cx.listener(move |view, _, window, cx| {
            cx.stop_propagation();
            promote(view, &stage, &candidate, window, cx);
        }))
        .off(off)
}

fn promote<V: Working>(
    view: &mut V,
    stage: &PipelineStage,
    candidate: &Release,
    window: &mut Window,
    cx: &mut Context<V>,
) {
    if !stage.environment.protected {
        return start(view, stage, candidate, window, cx);
    }
    let name = &stage.environment.name;
    let ask = Confirm::new(
        format!("Promote {} to {name}?", candidate.version),
        format!(
            "{name} is protected. The run checks the image and then waits until an approver decides. If the deploy or \
             the health check fails, it pauses and offers to retry, to roll back or to cancel. You may be asked to \
             grant access on the next page."
        ),
        "Ask for approval",
    );
    let (view, stage, candidate) = (cx.weak_entity(), stage.clone(), candidate.clone());
    confirm(
        ask,
        move |window, cx| {
            view.update(cx, |view, cx| start(view, &stage, &candidate, window, cx))
                .ok();
        },
        window,
        cx,
    );
}

fn start<V: Working>(
    view: &mut V,
    stage: &PipelineStage,
    candidate: &Release,
    window: &mut Window,
    cx: &mut Context<V>,
) {
    let (id, name, protected) = (
        stage.environment.id.clone(),
        stage.environment.name.clone(),
        stage.environment.protected,
    );
    let body = PromoteRequest {
        release_id: Some(candidate.id.clone()),
    };
    view.act(
        key(stage),
        move |api| api.promote(&id, &body),
        move |_, run: DeploymentRun, window, cx| {
            started(cx);
            if protected {
                // The question promised the next page: the execution, where the approval waits.
                window.close_sheet(cx);
                go(Route::execution(run.execution_id), cx);
            } else {
                toast::ok(format!("{} is on its way to {name}", run.release_version), window, cx);
            }
        },
        window,
        cx,
    );
}

#[cfg(test)]
mod tests {
    use sdi_client::models::DeploymentRunStatus;

    use super::*;

    #[test]
    fn a_stage_takes_one_deployment_at_a_time() {
        let mut stage = PipelineStage::default();
        assert_eq!(blocked(&stage), None);
        let mut with = |status, finished_at| {
            stage.last_run = Some(DeploymentRun {
                status,
                finished_at,
                ..Default::default()
            });
            blocked(&stage).is_some()
        };
        assert!(with(DeploymentRunStatus::Deploying, None));
        assert!(with(DeploymentRunStatus::Failed, None));
        assert!(!with(DeploymentRunStatus::Failed, Some(Default::default())));
        assert!(!with(DeploymentRunStatus::Succeeded, Some(Default::default())));
    }
}
