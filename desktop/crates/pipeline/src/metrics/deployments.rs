//! Deployments the provider tells of, whoever made them: also those that did not go through SDI.

use gpui::{AnyElement, Context, IntoElement, ParentElement as _, Styled as _, div};
use gpui_component::v_flex;
use sdi_client::models::{Deployment, DeploymentStats, DeploymentStatus, DeploymentsResponse, humanize};
use sdi_ui::parts::{
    Col, Facts, Frame, Shape, Stat, Stats, Status, Table, TableRow, Tone, button, cell, empty, ghost, open_url, region,
};
use sdi_ui::theme::dp;
use sdi_ui::{Working, icons, words};

use super::Metrics;
use crate::fetch::deployments_query;
use crate::labels::{commit_link, host_of, web_url};
use crate::sheet::opened;

fn status(status: DeploymentStatus) -> Status {
    use DeploymentStatus::*;
    let (word, tone, busy) = match status {
        Pending => ("Pending", Tone::Quiet, false),
        InProgress => ("Running", Tone::Accent, true),
        Succeeded => ("Succeeded", Tone::Good, false),
        Failed => ("Failed", Tone::Bad, false),
        // A newer one took its place.
        Inactive => ("Replaced", Tone::Quiet, false),
        Unspecified | Unrecognized => ("Unknown", Tone::Quiet, false),
    };
    Status::new(word, tone).busy(busy)
}

fn stats(stats: &DeploymentStats) -> Stats {
    let finished = stats.succeeded + stats.failed;
    let rate = if finished == 0 {
        words::NONE.to_owned()
    } else {
        words::percent(stats.success_rate)
    };
    Stats::new([
        Stat::new(rate, "Succeeded").note(
            format!("of {}", words::counted(finished, "finished deployment")),
            Tone::Quiet,
        ),
        Stat::new(words::number(stats.total), "Deployments"),
        Stat::new(words::number(stats.failed), "Failed"),
    ])
}

fn source(source: &str) -> String {
    match source {
        "github_deployment" => "GitHub deployment".into(),
        "workflow_run" => "Workflow run".into(),
        other => humanize(other),
    }
}

impl Metrics {
    fn refresh_deployments(&mut self, window: &mut gpui::Window, cx: &mut Context<Self>) {
        let project = self.project.clone();
        self.act(
            "refresh-deployments",
            move |api| api.list_deployments(&project, &deployments_query(true)),
            |this, fresh, _, cx| this.deployments.update(cx, |all, cx| all.put(fresh, cx)),
            window,
            cx,
        );
    }

    pub(super) fn deployments(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let known = self.deployments.read(cx).value().cloned();
        let has_any = known.as_ref().is_some_and(|d| !d.deployments.is_empty());
        let numbers = known
            .as_ref()
            .and_then(|d| d.stats.as_ref())
            .filter(|_| has_any)
            .map(|s| stats(s).into_any_element());
        let list = region(&self.deployments, Shape::Rows(8), cx, |all, cx| {
            self.deployment_table(all, cx)
        });
        let mut frame = Frame::new("Deployments").flush().child(list);
        if has_any {
            frame = frame.action(
                ghost("refresh-deployments", "Refresh")
                    .loading(self.work.is("refresh-deployments"))
                    .on_click(cx.listener(|this, _, window, cx| this.refresh_deployments(window, cx))),
            );
        }
        numbers.into_iter().chain([frame.into_any_element()]).collect()
    }

    fn deployment_table(&self, all: &DeploymentsResponse, cx: &mut Context<Self>) -> AnyElement {
        const COLS: [Col; 6] = [
            Col::flex("Environment", 1.),
            Col::flex("Branch or tag", 1.),
            Col::fixed("State", 110.),
            Col::flex("By", 0.8),
            Col::flex("Comes from", 0.9),
            Col::fixed("Created", 90.).right(),
        ];
        if all.deployments.is_empty() {
            let refresh = button("refresh-deployments", "Read them now")
                .loading(self.work.is("refresh-deployments"))
                .on_click(cx.listener(|this, _, window, cx| this.refresh_deployments(window, cx)))
                .into_any_element();
            let text =
                "GitHub deployments and the runs of deploy workflows are listed here once the provider tells of them.";
            return empty(icons::delivery(), "No deployments yet", text, Some(refresh), cx);
        }
        let rows: Vec<_> = all
            .deployments
            .iter()
            .take(self.shown)
            .map(|deployment| self.deployment_row(deployment, cx))
            .collect();
        v_flex()
            .w_full()
            .child(Table::new("deployments", COLS).rows(rows))
            .children(self.more("more-deployments", all.deployments.len(), cx))
            .into_any_element()
    }

    fn deployment_row(&self, deployment: &Deployment, cx: &mut Context<Self>) -> TableRow {
        let details =
            (self.open.as_deref() == Some(&deployment.id)).then(|| opened(self.deployment_details(deployment, cx)));
        let id = deployment.id.clone();
        TableRow::new([
            cell::name(words::or_none(&deployment.environment)),
            cell::text(deployment.r#ref.clone()),
            status(deployment.status).into_any_element(),
            cell::dim(deployment.creator.clone(), cx),
            cell::dim(source(&deployment.source), cx),
            cell::ago(deployment.created_at, cx),
        ])
        .on_click(cx.listener(move |this, _, _, cx| this.toggle(&id, cx)))
        .below(details)
    }

    fn deployment_details(&self, deployment: &Deployment, cx: &Context<Self>) -> AnyElement {
        let repository = self.repository(cx);
        let about = Some(deployment.description.clone()).filter(|d| !d.is_empty());
        let url = web_url(Some(&deployment.url)).map(|url| open_url(url.to_owned(), host_of(url).to_owned(), cx));
        Facts::new()
            .label_width(dp(120.))
            .maybe("About", about.map(|about| div().min_w_0().child(about)))
            .fact("Commit", commit_link(&deployment.commit_sha, repository.as_deref(), cx))
            .maybe("Address", url)
            .into_any_element()
    }
}
