//! The workflows that were found in the repository, and the jobs of one in a sheet.

use std::collections::BTreeMap;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, FontWeight, IntoElement, ParentElement as _, Render, Styled as _,
    Window, div,
};
use gpui_component::{h_flex, v_flex};
use sdi_client::models::{Pipeline, PipelineJob, humanize};
use sdi_ui::parts::{Col, Facts, Frame, Table, TableRow, cell, empty, ghost, mono, open_sheet, region_of};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{icons, words};

use super::Metrics;
use crate::setup;

fn provider(provider: &str) -> String {
    match provider {
        "github_actions" => "GitHub Actions".into(),
        "gitlab_ci" => "GitLab CI".into(),
        "circleci" => "CircleCI".into(),
        "azure_pipelines" => "Azure Pipelines".into(),
        other => humanize(other),
    }
}

/// A provider may give a workflow without a name the name of its file: the path stands beside it, so
/// the last part is enough.
fn name(workflow: &Pipeline) -> &str {
    if workflow.name.is_empty() || workflow.name == workflow.path {
        workflow.path.rsplit('/').next().unwrap_or(&workflow.path)
    } else {
        &workflow.name
    }
}

/// The jobs in an order in which they can run: each after those it needs. Jobs that need each other
/// keep the order of the file.
fn in_order(jobs: &[PipelineJob]) -> Vec<&PipelineJob> {
    let mut levels: BTreeMap<&str, usize> = BTreeMap::new();
    // As many passes as there are jobs reach the end of the longest chain.
    for _ in jobs {
        for job in jobs {
            let after = job
                .needs
                .iter()
                .filter(|need| **need != job.key)
                .filter_map(|need| levels.get(need.as_str()))
                .max()
                .map_or(0, |level| level + 1);
            levels.insert(&job.key, after.min(jobs.len()));
        }
    }
    let mut order: Vec<_> = jobs.iter().collect();
    order.sort_by_key(|job| levels.get(job.key.as_str()).copied().unwrap_or_default());
    order
}

impl Metrics {
    pub(super) fn workflows(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        const COLS: [Col; 4] = [
            Col::flex("Workflow", 1.),
            Col::flex("File", 1.5),
            Col::flex("Runs on", 1.),
            Col::fixed("Jobs", 60.).right(),
        ];
        let none = |cx: &mut Context<Self>| {
            let text = "The scan looks for files such as .github/workflows on the default branch and found none. The \
                        setup files are a start.";
            empty(icons::pipeline(), "No workflows found", text, None, cx)
        };
        let list = region_of(&self.workflows, 5, none, cx, |all, cx| {
            let rows = all.iter().map(|workflow| {
                let opened = workflow.clone();
                TableRow::new([
                    cell::name(name(workflow).to_owned()),
                    cell::mono(workflow.path.clone(), cx),
                    cell::dim(words::or_none(&workflow.triggers.join(", ")), cx),
                    cell::number(workflow.jobs.len() as i64),
                ])
                .on_click(move |_, window, cx| open(&opened, window, cx))
            });
            Table::new("workflows", COLS)
                .rows(rows.collect::<Vec<_>>())
                .into_any_element()
        });
        let project = self.project.clone();
        let files = ghost("files", "Setup files").on_click(move |_, window, cx| setup::open(&project, window, cx));
        vec![
            Frame::new("Workflows")
                .hint("found in the repository")
                .action(files)
                .flush()
                .child(list)
                .into_any_element(),
        ]
    }
}

fn open(workflow: &Pipeline, window: &mut Window, cx: &mut App) {
    let title = name(workflow).to_owned();
    let workflow = workflow.clone();
    let view = cx.new(|_| Workflow(workflow));
    open_sheet(title, dp(460.), view, window, cx);
}

struct Workflow(Pipeline);

fn job(job: &PipelineJob, jobs: &[PipelineJob], first: bool, cx: &App) -> AnyElement {
    let p = palette(cx);
    let title = |job: &PipelineJob| {
        if job.name.is_empty() {
            job.key.clone()
        } else {
            job.name.clone()
        }
    };
    let needs: Vec<String> = job
        .needs
        .iter()
        .map(|need| jobs.iter().find(|j| j.key == *need).map_or(need.clone(), title))
        .collect();
    v_flex()
        .w_full()
        .py(theme::MD)
        .gap(theme::XS)
        .when(!first, |s| s.border_t_1().border_color(p.hairline))
        .child(
            h_flex()
                .gap(theme::MD)
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .font_weight(FontWeight::MEDIUM)
                        .child(title(job)),
                )
                .child(div().flex_none().text_color(p.dim).child(job.runs_on.clone())),
        )
        .when(!needs.is_empty(), |s| {
            s.child(div().text_color(p.dim).child(format!("After {}", needs.join(", "))))
        })
        .children(job.steps.iter().enumerate().map(|(ix, step)| {
            h_flex()
                .items_start()
                .gap(theme::SM)
                .child(
                    div()
                        .flex_none()
                        .w(dp(16.))
                        .text_right()
                        .text_color(p.dim)
                        .font_features(theme::tabular())
                        .child((ix + 1).to_string()),
                )
                .child(div().min_w_0().flex_1().child(step.clone()))
        }))
        .into_any_element()
}

impl Render for Workflow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let workflow = &self.0;
        let jobs = in_order(&workflow.jobs);
        v_flex()
            .w_full()
            .pb(theme::XL)
            .gap(theme::LG)
            .text_size(theme::BODY)
            .child(
                Facts::new()
                    .label_width(dp(90.))
                    .fact("File", mono(workflow.path.clone(), cx))
                    .text("Provider", provider(&workflow.provider))
                    .text("Runs on", workflow.triggers.join(", ")),
            )
            .child(
                v_flex().w_full().children(
                    jobs.iter()
                        .enumerate()
                        .map(|(ix, one)| job(one, &workflow.jobs, ix == 0, cx)),
                ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(key: &str, needs: &[&str]) -> PipelineJob {
        PipelineJob {
            key: key.into(),
            needs: needs.iter().map(|n| (*n).into()).collect(),
            ..Default::default()
        }
    }

    fn keys(jobs: &[PipelineJob]) -> Vec<&str> {
        in_order(jobs).iter().map(|j| j.key.as_str()).collect()
    }

    #[test]
    fn a_job_comes_after_those_it_needs() {
        let jobs = [of("deploy", &["image"]), of("image", &["test"]), of("test", &[])];
        assert_eq!(keys(&jobs), ["test", "image", "deploy"]);
    }

    #[test]
    fn jobs_that_need_each_other_end() {
        let jobs = [of("a", &["b"]), of("b", &["a"]), of("c", &["gone", "c"])];
        assert_eq!(keys(&jobs).len(), 3);
    }
}
