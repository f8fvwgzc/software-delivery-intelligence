//! The pipeline of a project: one image on its way through the environments, and under that picture
//! the releases there are and what was deployed before.

mod new_release;
mod promote;
mod rollback;
mod stage;
mod stages;
mod tables;

use gpui::{
    AnyElement, Context, Entity, IntoElement, ParentElement as _, Render, SharedString, Styled as _, Subscription,
    Window,
};
use gpui_component::h_flex;
use sdi_client::models::{DeliveryPipeline, DeploymentRun, Release, Role};
use sdi_ui::parts::{Frame, Off as _, Page, Shape, button, empty, ghost, placeholder, region};
use sdi_ui::theme::{self, dp};
use sdi_ui::{Query, Work, Working, icons, needs};

use crate::paged::Paged;
use crate::{environment, fetch, setup};

pub struct Board {
    project: SharedString,
    pipeline: Entity<Query<DeliveryPipeline>>,
    releases: Paged<Release>,
    runs: Paged<DeploymentRun>,
    work: Work,
    _subscriptions: Vec<Subscription>,
}

impl Working for Board {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

impl Board {
    pub fn new(project: SharedString, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let pipeline = Query::new(fetch::pipeline(&project), cx);
        let releases = Query::new(fetch::releases(&project), cx);
        let runs = Query::new(fetch::runs(&project, fetch::PAGE), cx);
        let subscriptions = vec![
            cx.observe(&pipeline, |_, _, cx| cx.notify()),
            cx.observe(&releases, |_, _, cx| cx.notify()),
            cx.observe(&runs, |_, _, cx| cx.notify()),
        ];
        Self {
            project,
            pipeline,
            releases: Paged::new(releases),
            runs: Paged::new(runs),
            work: Work::default(),
            _subscriptions: subscriptions,
        }
    }

    fn no_stages(&self, cx: &mut Context<Self>) -> AnyElement {
        let (project, files) = (self.project.clone(), self.project.clone());
        let add = button("first-environment", "Add an environment")
            .on_click(move |_, window, cx| environment::open(&project, None, window, cx))
            .off(needs(Role::Admin, cx));
        let generate =
            ghost("first-files", "Setup files").on_click(move |_, window, cx| setup::open(&files, window, cx));
        let text = "A release goes through your environments in order, and every step passes your policies.";
        let actions = h_flex().gap(theme::SM).child(add).child(generate).into_any_element();
        empty(icons::pipeline(), "No environments yet", text, Some(actions), cx)
    }
}

impl Render for Board {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pipeline = self.pipeline.read(cx).value();
        let has_stages = pipeline.is_none_or(|pipeline| !pipeline.stages.is_empty());
        // Without a stage, a list of nothing and another one say no more than the first sentence.
        let (has_releases, has_runs) = (!self.releases.items(cx).is_empty(), !self.runs.items(cx).is_empty());
        if !has_stages && !has_releases && !has_runs {
            return Page::new("Pipeline").fill().child(placeholder(self.no_stages(cx)));
        }
        let picture = region(&self.pipeline, Shape::Block(dp(150.)), cx, |pipeline, cx| {
            if pipeline.stages.is_empty() {
                self.no_stages(cx)
            } else {
                self.stages(&pipeline.stages, window, cx)
            }
        });
        let (project, files, release) = (self.project.clone(), self.project.clone(), self.project.clone());
        let mut environments = Frame::new("Environments").flush().child(picture);
        if has_stages {
            environments = environments
                .action(ghost("files", "Setup files").on_click(move |_, window, cx| setup::open(&files, window, cx)))
                .action(
                    ghost("add-environment", "Add an environment")
                        .on_click(move |_, window, cx| environment::open(&project, None, window, cx))
                        .off(needs(Role::Admin, cx)),
                );
        }
        let releases = Frame::new("Releases")
            .action(
                ghost("new-release", "New release")
                    .on_click(move |_, window, cx| new_release::open(&release, window, cx))
                    .off(needs(Role::Member, cx)),
            )
            .flush()
            .child(self.release_table(cx));
        let history = Frame::new("History").flush().child(self.run_table(cx));
        let page = Page::new("Pipeline").child(environments);
        let page = if has_stages || has_releases {
            page.child(releases)
        } else {
            page
        };
        if has_stages || has_runs {
            page.child(history)
        } else {
            page
        }
    }
}
