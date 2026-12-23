//! The runs of the workflows at the provider, and why the failed ones failed.

use gpui::{AnyElement, Context, IntoElement, ParentElement as _, Styled as _, div};
use gpui_component::{h_flex, v_flex};
use sdi_client::models::{PipelineRun, PipelineRunsResponse, PipelineStats, RunStatus};
use sdi_ui::parts::{
    Col, Facts, Frame, Shape, Stat, Stats, Status, Table, TableRow, Tone, button, cell, empty, ghost, open_url, region,
};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{Working, icons, words};

use super::Metrics;
use crate::fetch::builds_query;
use crate::labels::{commit_link, seconds, web_url};
use crate::sheet::opened;

fn status(status: RunStatus) -> Status {
    use RunStatus::*;
    let (word, tone, busy) = match status {
        Queued => ("Queued", Tone::Quiet, false),
        InProgress => ("Running", Tone::Accent, true),
        Succeeded => ("Succeeded", Tone::Good, false),
        Failed => ("Failed", Tone::Bad, false),
        Cancelled => ("Cancelled", Tone::Quiet, false),
        Skipped => ("Skipped", Tone::Quiet, false),
        Unspecified | Unrecognized => ("Unknown", Tone::Quiet, false),
    };
    Status::new(word, tone).busy(busy)
}

fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or_default()
}

fn stats(stats: &PipelineStats) -> Stats {
    let finished = stats.succeeded + stats.failed;
    let rate = if finished == 0 {
        words::NONE.to_owned()
    } else {
        words::percent(stats.success_rate)
    };
    Stats::new([
        Stat::new(rate, "Succeeded").note(
            format!("of {}", words::counted(finished, "finished build")),
            Tone::Quiet,
        ),
        Stat::new(seconds(stats.avg_duration_seconds), "Average time"),
        Stat::new(words::number(stats.failed), "Failed"),
    ])
}

impl Metrics {
    fn refresh_builds(&mut self, window: &mut gpui::Window, cx: &mut Context<Self>) {
        let project = self.project.clone();
        self.act(
            "refresh-builds",
            move |api| api.list_pipeline_runs(&project, &builds_query(true)),
            |this, fresh, _, cx| this.builds.update(cx, |builds, cx| builds.put(fresh, cx)),
            window,
            cx,
        );
    }

    pub(super) fn builds(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let known = self.builds.read(cx).value().cloned();
        let has_any = known.as_ref().is_some_and(|b| !b.runs.is_empty());
        let numbers = known
            .as_ref()
            .and_then(|b| b.stats.as_ref())
            .filter(|_| has_any)
            .map(|s| stats(s).into_any_element());
        let list = region(&self.builds, Shape::Rows(8), cx, |builds, cx| {
            self.build_table(builds, cx)
        });
        let mut frame = Frame::new("Builds").flush().child(list);
        if has_any {
            frame = frame.action(
                ghost("refresh-builds", "Refresh")
                    .loading(self.work.is("refresh-builds"))
                    .on_click(cx.listener(|this, _, window, cx| this.refresh_builds(window, cx))),
            );
        }
        if let Some(at) = known.as_ref().and_then(|b| b.synced_at) {
            frame = frame.hint(format!("read {}", words::ago(at)));
        }
        numbers.into_iter().chain([frame.into_any_element()]).collect()
    }

    fn build_table(&self, builds: &PipelineRunsResponse, cx: &mut Context<Self>) -> AnyElement {
        const COLS: [Col; 6] = [
            Col::flex("Workflow", 1.3),
            Col::flex("Commit", 1.6),
            Col::flex("Branch", 1.),
            Col::fixed("State", 100.),
            Col::fixed("Took", 70.).right(),
            Col::fixed("Started", 90.).right(),
        ];
        if builds.runs.is_empty() {
            let refresh = button("refresh-builds", "Read them now")
                .loading(self.work.is("refresh-builds"))
                .on_click(cx.listener(|this, _, window, cx| this.refresh_builds(window, cx)))
                .into_any_element();
            let text = "Nothing ran at the provider for this repository, or its runs were not read yet.";
            return empty(icons::pipeline(), "No builds yet", text, Some(refresh), cx);
        }
        let rows: Vec<_> = builds
            .runs
            .iter()
            .take(self.shown)
            .map(|run| self.build_row(run, cx))
            .collect();
        v_flex()
            .w_full()
            .child(Table::new("builds", COLS).rows(rows))
            .children(self.more("more-builds", builds.runs.len(), cx))
            .into_any_element()
    }

    fn build_row(&self, run: &PipelineRun, cx: &mut Context<Self>) -> TableRow {
        let details = (self.open.as_deref() == Some(&run.id)).then(|| opened(self.build_details(run, cx)));
        let name = h_flex()
            .min_w_0()
            .gap(theme::ICON_GAP)
            .child(cell::name(run.pipeline_name.clone()))
            .child(
                div()
                    .flex_none()
                    .text_color(palette(cx).dim)
                    .child(format!("#{}", run.run_number)),
            );
        let id = run.id.clone();
        TableRow::new([
            name.into_any_element(),
            cell::text(first_line(&run.commit_message).to_owned()),
            cell::dim(run.branch.clone(), cx),
            status(run.status).into_any_element(),
            cell::dim(seconds(run.duration_seconds), cx),
            cell::maybe_ago(run.started_at, cx),
        ])
        .on_click(cx.listener(move |this, _, _, cx| this.toggle(&id, cx)))
        .below(details)
    }

    /// Where it failed, why, and what may help; then who started it.
    fn build_details(&self, run: &PipelineRun, cx: &Context<Self>) -> AnyElement {
        let mut facts = Facts::new().label_width(dp(120.));
        if let Some(failure) = &run.failure {
            let place = [failure.job.as_str(), failure.step.as_str()]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(", ");
            facts = facts
                .text("Failed at", place)
                .text("What went wrong", &failure.summary)
                .text("What may help", &failure.suggested_fix);
        }
        let repository = self.repository(cx);
        facts
            .fact("Commit", commit_link(&run.commit_sha, repository.as_deref(), cx))
            .text("Started by", started_by(&run.actor, &run.event))
            .maybe(
                "All about it",
                web_url(Some(&run.html_url)).map(|url| open_url(url.to_owned(), "Open the run", cx)),
            )
            .into_any_element()
    }
}

/// `octocat` and `pull_request` are "octocat, pull request".
fn started_by(actor: &str, event: &str) -> String {
    let event = event.replace('_', " ");
    match (actor.is_empty(), event.is_empty()) {
        (false, false) => format!("{actor}, {event}"),
        (true, _) => event,
        (_, true) => actor.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_build_says_who_and_what_started_it() {
        assert_eq!(started_by("octocat", "pull_request"), "octocat, pull request");
        assert_eq!(started_by("", "schedule"), "schedule");
        assert_eq!(started_by("octocat", ""), "octocat");
        assert_eq!(first_line("Fix it\n\nLong"), "Fix it");
        assert_eq!(first_line(""), "");
    }
}
