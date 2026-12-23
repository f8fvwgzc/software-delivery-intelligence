//! How well a project delivers: the four numbers that say it, how mature its setup is, and the
//! builds, deployments and workflows they come from.

mod builds;
mod deployments;
mod numbers;
mod overview;
mod workflows;

use gpui::{AnyElement, Context, Entity, IntoElement, Render, SharedString, Subscription, Window};
use sdi_client::models::{
    DeliveryPipeline, DeploymentRun, DeploymentsResponse, MaturityScore, Pattern, Pipeline, PipelineRunsResponse,
    Project,
};
use sdi_ui::parts::{Page, more_rows, tabs};
use sdi_ui::{Query, Work, Working};

use crate::fetch;

/// Runs of the pipeline that the numbers are taken from.
const RUNS: i64 = 200;

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Overview,
    Builds,
    Deployments,
    Workflows,
}

impl Tab {
    const ALL: [Tab; 4] = [Tab::Overview, Tab::Builds, Tab::Deployments, Tab::Workflows];
}

pub struct Metrics {
    project: SharedString,
    tab: Tab,
    pipeline: Entity<Query<DeliveryPipeline>>,
    runs: Entity<Query<Vec<DeploymentRun>>>,
    maturity: Entity<Query<MaturityScore>>,
    patterns: Entity<Query<Vec<Pattern>>>,
    builds: Entity<Query<PipelineRunsResponse>>,
    deployments: Entity<Query<DeploymentsResponse>>,
    workflows: Entity<Query<Vec<Pipeline>>>,
    projects: Entity<Query<Vec<Project>>>,
    /// The row that shows its details.
    open: Option<String>,
    /// How many rows of the open table are shown.
    shown: usize,
    work: Work,
    _subscriptions: Vec<Subscription>,
}

/// Rows of a table before somebody asks for the rest.
const FIRST: usize = 12;

impl Working for Metrics {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

impl Metrics {
    pub fn new(project: SharedString, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let pipeline = Query::new(fetch::pipeline(&project), cx);
        let runs = Query::new(fetch::runs(&project, RUNS), cx);
        let maturity = Query::new(fetch::maturity(&project), cx);
        let patterns = Query::new(fetch::patterns(), cx);
        let builds = Query::new(fetch::builds(&project), cx);
        let deployments = Query::new(fetch::deployments(&project), cx);
        let workflows = Query::new(fetch::workflows(&project), cx);
        let projects = Query::new(fetch::projects(), cx);
        let subscriptions = vec![
            cx.observe(&pipeline, |_, _, cx| cx.notify()),
            cx.observe(&runs, |_, _, cx| cx.notify()),
            cx.observe(&maturity, |_, _, cx| cx.notify()),
            cx.observe(&patterns, |_, _, cx| cx.notify()),
            cx.observe(&builds, |_, _, cx| cx.notify()),
            cx.observe(&deployments, |_, _, cx| cx.notify()),
            cx.observe(&workflows, |_, _, cx| cx.notify()),
            cx.observe(&projects, |_, _, cx| cx.notify()),
        ];
        Self {
            project,
            tab: Tab::Overview,
            pipeline,
            runs,
            maturity,
            patterns,
            builds,
            deployments,
            workflows,
            projects,
            open: None,
            shown: FIRST,
            work: Work::default(),
            _subscriptions: subscriptions,
        }
    }

    /// Opens the details of a row, and closes those of the one before.
    fn toggle(&mut self, id: &str, cx: &mut Context<Self>) {
        self.open = (self.open.as_deref() != Some(id)).then(|| id.to_owned());
        cx.notify();
    }

    fn repository(&self, cx: &Context<Self>) -> Option<String> {
        let projects = self.projects.read(cx).value()?;
        let project = projects.iter().find(|p| p.id == self.project.as_ref())?;
        Some(project.repo_url.clone())
    }

    /// The line under a table that shows a part of its rows.
    fn more(&self, id: &'static str, all: usize, cx: &Context<Self>) -> Option<AnyElement> {
        let rest = all.checked_sub(self.shown).filter(|rest| *rest > 0)?;
        let on_click = cx.listener(|this: &mut Self, _, _, cx| {
            this.shown = usize::MAX;
            cx.notify();
        });
        Some(more_rows(id, format!("Show {rest} more"), on_click, cx))
    }
}

impl Render for Metrics {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let selected = Tab::ALL.iter().position(|tab| *tab == self.tab).unwrap_or_default();
        let bar = tabs(
            "metrics-tabs",
            ["Overview", "Builds", "Deployments", "Workflows"].map(|label| (label, None)),
            selected,
            move |ix, _, cx| {
                view.update(cx, |this, cx| {
                    (this.tab, this.open, this.shown) = (Tab::ALL[ix], None, FIRST);
                    cx.notify();
                })
            },
            cx,
        );
        let content = match self.tab {
            Tab::Overview => self.overview(window, cx),
            Tab::Builds => self.builds(cx),
            Tab::Deployments => self.deployments(cx),
            Tab::Workflows => self.workflows(cx),
        };
        Page::new("Metrics").tabs(bar).children(content)
    }
}
