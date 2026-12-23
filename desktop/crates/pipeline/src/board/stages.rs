//! The picture of the pipeline: the stages on one line, in the order a release goes through them.
//! Where there is no room for the line it runs down instead.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use gpui_component::{WindowExt as _, h_flex, v_flex};
use sdi_client::models::{DeploymentRun, DeploymentRunStatus, PipelineStage, Release};
use sdi_ui::parts::{Tone, button, cell, dot, primary, tip};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{Route, Working, go, icons, words};

use super::promote::promote_button;
use super::{Board, stage};
use crate::labels::{is_open, live_since, needs_attention, stage_status};
use crate::run;

/// A stage needs this much for its words and its button, in design pixels.
const LEAST: f32 = 172.;

/// Whether the stages stand beside each other.
fn beside(stages: usize, room: f32) -> bool {
    room / stages.max(1) as f32 >= LEAST
}

/// What a stage asks for next.
#[derive(Debug, PartialEq)]
enum Next<'a> {
    /// A run is not over.
    Run(&'a DeploymentRun),
    Promote(&'a Release),
    UpToDate,
    Nothing,
}

fn next(stage: &PipelineStage) -> Next<'_> {
    if let Some(run) = stage.last_run.as_ref().filter(|run| is_open(run)) {
        return Next::Run(run);
    }
    match (&stage.candidate, &stage.current) {
        (Some(candidate), _) => Next::Promote(candidate),
        (None, Some(_)) => Next::UpToDate,
        (None, None) => Next::Nothing,
    }
}

/// The mark of a stage on the line: filled where something runs. The colour of its state is by the
/// word that says it.
fn mark(stage: &PipelineStage) -> Tone {
    if stage.current.is_some() {
        Tone::Plain
    } else {
        Tone::Quiet
    }
}

/// The button, or the quiet words, for what a stage asks for next. It is black where the stage stands
/// alone; in the picture several have one.
pub(super) fn next_action<V: Working>(
    main: bool,
    stage: &PipelineStage,
    busy: bool,
    cx: &Context<V>,
) -> Option<AnyElement> {
    let run = match next(stage) {
        Next::Run(run) => run.clone(),
        Next::Promote(candidate) => return Some(promote_button(main, stage, candidate, busy, cx)),
        Next::UpToDate | Next::Nothing => return None,
    };
    let (words, decides) = match (needs_attention(&run), run.status) {
        (true, _) => ("Resolve", true),
        (_, DeploymentRunStatus::AwaitingApproval) => ("Review", true),
        _ => ("Follow", false),
    };
    let id = SharedString::from(format!("run-{}", run.id));
    let make = if main && decides { primary } else { button };
    let button = make(id, words).on_click(move |_, window, cx| {
        cx.stop_propagation();
        if decides {
            window.close_sheet(cx);
            go(Route::execution(run.execution_id.clone()), cx);
        } else {
            run::open(&run, window, cx);
        }
    });
    Some(button.into_any_element())
}

impl Board {
    pub(super) fn stages(&self, stages: &[PipelineStage], window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let room = theme::room(window, cx) - 32.;
        if beside(stages.len(), room.min(1200.)) {
            let columns = stages.iter().enumerate().map(|(ix, stage)| {
                let next = stages.get(ix + 1);
                self.column(ix, stage, next.map(|n| n.environment.auto_promote), cx)
            });
            return h_flex()
                .w_full()
                .items_stretch()
                .pt(theme::SM)
                .children(columns.collect::<Vec<_>>())
                .into_any_element();
        }
        let last = stages.len().saturating_sub(1);
        let rows = stages
            .iter()
            .enumerate()
            .map(|(ix, stage)| self.line(ix, stage, ix == last, cx));
        v_flex().w_full().children(rows.collect::<Vec<_>>()).into_any_element()
    }

    /// The name of a stage and what guards it.
    fn name(stage: &PipelineStage, cx: &Context<Self>) -> AnyElement {
        let p = palette(cx);
        let environment = &stage.environment;
        h_flex()
            .min_w_0()
            .gap(theme::ICON_GAP)
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .child(environment.name.clone()),
            )
            .when(environment.protected, |s| {
                s.child(
                    div()
                        .id("protected")
                        .flex_none()
                        .child(icons::lock().size(theme::ICON_INLINE).text_color(p.dim))
                        .tooltip(tip("Protected: every deployment needs an approval")),
                )
            })
            .into_any_element()
    }

    /// The commit of what runs, and since when; or, while a run is not over, what it brings.
    fn facts(stage: &PipelineStage, cx: &Context<Self>) -> AnyElement {
        let p = palette(cx);
        let line = h_flex()
            .min_w_0()
            .gap(theme::ICON_GAP)
            .text_size(theme::CAPTION)
            .text_color(p.dim);
        if let Next::Run(run) = next(stage) {
            let words = format!("{}, started {}", run.release_version, words::ago(run.created_at));
            return line.child(div().min_w_0().truncate().child(words)).into_any_element();
        }
        let since = live_since(stage).map(|at| cell::ago(at, cx));
        let commit = stage
            .current
            .as_ref()
            .map(|r| div().font_family(theme::mono(cx)).child(words::sha(&r.commit_sha)));
        line.children(since).children(commit).into_any_element()
    }

    fn action(&self, stage: &PipelineStage, cx: &Context<Self>) -> AnyElement {
        let busy = self.work.is(&super::promote::key(stage));
        next_action(false, stage, busy, cx).unwrap_or_else(|| {
            let words = match stage.current {
                Some(_) => "Up to date",
                None => "No release to promote yet",
            };
            div()
                .flex_none()
                .text_size(theme::CAPTION)
                .text_color(palette(cx).dim)
                .child(words)
                .into_any_element()
        })
    }

    fn version(stage: &PipelineStage) -> SharedString {
        let current = stage.current.as_ref();
        current.map_or_else(|| words::NONE.into(), |r| r.version.clone().into())
    }

    fn open_stage(&self, stage: &PipelineStage) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static {
        let (project, id, name) = (
            self.project.clone(),
            stage.environment.id.clone(),
            stage.environment.name.clone(),
        );
        move |_, window, cx| stage::open(&project, &id, &name, window, cx)
    }

    /// A stage on the line from left to right. `auto` says whether the next one takes a release by
    /// itself; `None` ends the line.
    fn column(&self, ix: usize, stage: &PipelineStage, auto: Option<bool>, cx: &Context<Self>) -> AnyElement {
        let p = palette(cx);
        let line = || div().flex_1().h(px(1.)).bg(p.line_strong);
        let rail = h_flex()
            .w_full()
            .h(dp(18.))
            .pl(theme::SM)
            .gap(theme::SM)
            .child(dot(("stage-dot", ix), mark(stage), false, &p))
            .when_some(auto, |s, auto| {
                s.child(line()).when(auto, |s| {
                    s.child(
                        div()
                            .id("auto")
                            .flex_none()
                            .text_size(theme::LABEL)
                            .text_color(p.dim)
                            .child("auto")
                            .tooltip(tip(
                                "What succeeds here goes on by itself. Policy and approvals still hold.",
                            )),
                    )
                    .child(line())
                })
            });
        let body = v_flex()
            .id(("stage", ix))
            .w_full()
            .flex_1()
            .px(theme::SM)
            .py(theme::SM)
            .gap(dp(6.))
            .rounded(theme::RADIUS_ROW)
            .cursor_pointer()
            .hover(move |s| s.bg(p.hover))
            .on_click(self.open_stage(stage))
            .child(Self::name(stage, cx))
            .child(
                div()
                    .w_full()
                    .truncate()
                    .text_size(theme::TITLE)
                    .font_weight(FontWeight::SEMIBOLD)
                    .font_features(theme::tabular())
                    .child(Self::version(stage)),
            )
            .child(stage_status(stage))
            .child(h_flex().h(dp(16.)).child(Self::facts(stage, cx)))
            .child(h_flex().h(dp(34.)).child(self.action(stage, cx)));
        v_flex()
            .flex_1()
            .min_w_0()
            .child(rail)
            .child(div().w_full().flex_1().pr(theme::SM).child(body))
            .into_any_element()
    }

    /// A stage on the line from top to bottom.
    fn line(&self, ix: usize, stage: &PipelineStage, last: bool, cx: &Context<Self>) -> AnyElement {
        let p = palette(cx);
        let half = |shown: bool| div().w(px(1.)).flex_1().when(shown, |s| s.bg(p.line_strong));
        let rail = v_flex()
            .flex_none()
            .w(dp(6.))
            .h_full()
            .items_center()
            .gap(theme::ICON_GAP)
            .child(half(ix > 0))
            .child(dot(("stage-dot", ix), mark(stage), false, &p))
            .child(half(!last));
        let auto = ix > 0 && stage.environment.auto_promote;
        h_flex()
            .id(("stage", ix))
            .w_full()
            .h(dp(58.))
            .px(theme::SM)
            .gap(theme::MD)
            .rounded(theme::RADIUS_ROW)
            .cursor_pointer()
            .hover(move |s| s.bg(p.hover))
            .on_click(self.open_stage(stage))
            .child(rail)
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(dp(2.))
                    .child(Self::name(stage, cx))
                    .when(auto, |s| {
                        s.child(
                            div()
                                .text_size(theme::CAPTION)
                                .text_color(p.dim)
                                .child("Promotes by itself"),
                        )
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(theme::HEADING)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(Self::version(stage)),
            )
            .child(
                v_flex()
                    .flex_none()
                    .w(dp(190.))
                    .gap(dp(2.))
                    .child(stage_status(stage))
                    .child(Self::facts(stage, cx)),
            )
            .child(
                h_flex()
                    .flex_none()
                    .w(dp(150.))
                    .justify_end()
                    .child(self.action(stage, cx)),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stages_stand_beside_each_other_while_there_is_room() {
        assert!(beside(3, 728.));
        assert!(beside(4, 728.));
        assert!(!beside(5, 728.));
        assert!(beside(6, 1108.));
        assert!(beside(0, 728.));
    }

    #[test]
    fn a_run_that_is_not_over_comes_before_the_next_release() {
        let mut stage = PipelineStage {
            candidate: Some(Release::default()),
            ..Default::default()
        };
        assert!(matches!(next(&stage), Next::Promote(_)));
        stage.last_run = Some(DeploymentRun {
            status: DeploymentRunStatus::Verifying,
            ..Default::default()
        });
        assert!(matches!(next(&stage), Next::Run(_)));
        stage = PipelineStage::default();
        assert_eq!(next(&stage), Next::Nothing);
        stage.current = Some(Release::default());
        assert_eq!(next(&stage), Next::UpToDate);
    }
}
