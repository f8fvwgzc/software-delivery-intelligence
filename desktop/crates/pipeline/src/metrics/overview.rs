//! The four numbers, how they moved, and how mature the setup is.

use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, IntoElement, ParentElement as _, Styled as _, Window, div};
use gpui_component::{h_flex, v_flex};
use sdi_client::models::{DeliveryPipeline, DeploymentRun, MaturityAxis, MaturityScore, humanize};
use sdi_ui::parts::{Col, Frame, Meter, Shape, Stat, Stats, Table, TableRow, Tone, cell, link, region, sparkline};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{Route, words};

use super::numbers::{a_week, build_times, middle, time_to_recover};
use super::{Metrics, RUNS};
use crate::labels::seconds;
use crate::sheet::opened;

/// So much of a sentence stands in the column in a narrow window. A longer one is whole in the details.
const SEEN: usize = 48;

/// The axes with the least first: that is where work pays.
fn weakest_first(axes: &[MaturityAxis]) -> Vec<&MaturityAxis> {
    let mut axes: Vec<_> = axes.iter().collect();
    axes.sort_by_key(|axis| axis.score);
    axes
}

/// Only a weak area has a colour.
fn score_tone(score: i64) -> Tone {
    match score {
        ..40 => Tone::Bad,
        40..60 => Tone::Warn,
        _ => Tone::Quiet,
    }
}

fn stats(pipeline: &DeliveryPipeline, runs: &[DeploymentRun]) -> Stats {
    let finished = pipeline.finished_runs30d;
    // Without a finished run there is no rate: a dash, not a perfect or a terrible one.
    let failed = if finished == 0 {
        words::NONE.to_owned()
    } else {
        words::percent(1. - pipeline.success_rate)
    };
    let of = match finished {
        0 => "nothing finished yet".to_owned(),
        n => format!("of {}", words::counted(n, "deployment")),
    };
    let recover = time_to_recover(runs).map_or_else(|| words::NONE.into(), words::duration);
    Stats::new([
        Stat::new(words::number(pipeline.deployments30d), "Deployments").note("in 30 days", Tone::Quiet),
        Stat::new(seconds(pipeline.lead_time_seconds), "Lead time").note("release to last stage", Tone::Quiet),
        Stat::new(failed, "Failed").note(of, Tone::Quiet),
        Stat::new(recover, "Time to recover").note("after a failed one", Tone::Quiet),
    ])
}

impl Metrics {
    pub(super) fn overview(&self, window: &Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let runs = self.runs.read(cx).value().cloned().unwrap_or_default();
        let numbers = region(&self.pipeline, Shape::Block(dp(76.)), cx, |pipeline, _| {
            stats(pipeline, &runs).into_any_element()
        });
        let charts = self.charts(&runs, window, cx);
        [numbers].into_iter().chain(charts).chain([self.maturity(cx)]).collect()
    }

    fn charts(&self, runs: &[DeploymentRun], window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let weeks = a_week(runs, runs.len() as i64 >= RUNS, chrono::Utc::now());
        let builds = self.builds.read(cx).value().cloned().unwrap_or_default();
        let times = build_times(&builds.runs);
        let now = weeks.last().map(|n| format!("{n:.0} this week"));
        let usual = middle(&times).map(|time| format!("{} usually", seconds(time as i64)));
        let chart = |title: &'static str, hint: Option<String>, values: Vec<f64>, cx: &Context<Self>| {
            let mut frame = Frame::new(title).child(sparkline(values, dp(56.), Tone::Plain, cx));
            if let Some(hint) = hint {
                frame = frame.hint(hint);
            }
            div().flex_1().min_w_0().child(frame)
        };
        // One point is no line: a new project has no charts instead of two empty ones.
        let left = (weeks.len() > 1).then(|| chart("Deployments a week", now, weeks, cx));
        let right = (times.len() > 1).then(|| chart("Build time", usual, times, cx));
        if left.is_none() && right.is_none() {
            return None;
        }
        let narrow = theme::room(window, cx) < 560.;
        let charts = h_flex()
            .w_full()
            .items_start()
            .gap(theme::XXL)
            .when(narrow, |s| s.flex_col())
            .children(left)
            .children(right);
        Some(charts.into_any_element())
    }

    fn maturity(&self, cx: &mut Context<Self>) -> AnyElement {
        let known = self.maturity.read(cx).value().cloned();
        let list = region(&self.maturity, Shape::Rows(6), cx, |score, cx| self.axes(score, cx));
        let mut frame = Frame::new("Maturity").flush().child(list);
        if let Some(score) = known.filter(|score| !score.axes.is_empty()) {
            frame = frame.hint(format!(
                "{} of 100, {}",
                score.overall,
                humanize(&score.stage).to_lowercase()
            ));
        }
        frame.into_any_element()
    }

    fn axes(&self, score: &MaturityScore, cx: &mut Context<Self>) -> AnyElement {
        const COLS: [Col; 4] = [
            Col::fixed("Area", 150.),
            Col::flex("Found", 1.),
            Col::fixed("", 120.),
            Col::fixed("Score", 60.).right(),
        ];
        let rows = weakest_first(&score.axes).into_iter().map(|axis| {
            let key = format!("axis/{}", axis.key);
            let details = (self.open.as_deref() == Some(&key)).then(|| opened(self.axis_details(axis, cx)));
            TableRow::new([
                cell::name(axis.label.clone()),
                cell::dim(axis.summary.clone(), cx),
                Meter::new(axis.score as f64 / 100., score_tone(axis.score)).into_any_element(),
                cell::number(axis.score),
            ])
            .on_click(cx.listener(move |this, _, _, cx| this.toggle(&key, cx)))
            .below(details)
        });
        let rows: Vec<_> = rows.collect();
        Table::new("maturity", COLS).rows(rows).into_any_element()
    }

    /// Why an area has its score, and which patterns raise it.
    fn axis_details(&self, axis: &MaturityAxis, cx: &Context<Self>) -> AnyElement {
        let p = palette(cx);
        let patterns = self.patterns.read(cx).value().cloned().unwrap_or_default();
        let names = axis
            .recommended_patterns
            .iter()
            .filter_map(|id| patterns.iter().find(|pattern| pattern.id == *id));
        let names: Vec<_> = names.map(|pattern| pattern.name.clone()).collect();
        v_flex()
            .w_full()
            .gap(theme::XS)
            .text_size(theme::BODY)
            .when(axis.summary.chars().count() > SEEN, |s| {
                s.child(div().child(axis.summary.clone()))
            })
            .children(
                axis.findings
                    .iter()
                    .map(|finding| div().text_color(p.dim).child(finding.clone())),
            )
            .when(!names.is_empty(), |s| {
                s.child(
                    h_flex()
                        .pt(theme::XS)
                        .gap(theme::ICON_GAP)
                        .flex_wrap()
                        .child(div().text_color(p.dim).child("Patterns that help:"))
                        .child(link(Route::Patterns, names.join(", "), cx)),
                )
            })
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_weakest_area_is_first_and_loudest() {
        let of = |key: &str, score| MaturityAxis {
            key: key.into(),
            score,
            ..Default::default()
        };
        let axes = [of("tests", 80), of("security", 30), of("release", 55)];
        let order: Vec<_> = weakest_first(&axes).iter().map(|a| a.key.as_str()).collect();
        assert_eq!(order, ["security", "release", "tests"]);
        assert_eq!([30, 55, 80].map(score_tone), [Tone::Bad, Tone::Warn, Tone::Quiet]);
    }
}
