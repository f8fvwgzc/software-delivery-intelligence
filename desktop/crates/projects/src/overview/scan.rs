//! How a scan goes, step by step, and why it failed.

use gpui::{AnyElement, Context, IntoElement, ParentElement as _, SharedString, Styled as _, div};
use gpui_component::{h_flex, v_flex};
use sdi_client::models::{Project, ProjectStatus, Scan, ScanStage, ScanStatus, StageStatus};
use sdi_ui::parts::{Frame, Meter, Shape, Status, Tone, cell, ghost, note, region};
use sdi_ui::theme::{self, dp, palette};

use super::{OverviewView, of_all};

impl OverviewView {
    /// Nothing for a project whose last scan went well: its page says when that was.
    pub(super) fn scan_region(&self, project: &Project, cx: &mut Context<Self>) -> Option<AnyElement> {
        if project.status == ProjectStatus::Ready {
            return None;
        }
        let Some(scan) = &self.scan else {
            let text = "The repository is in the queue. What the scan does appears here as soon as it starts.";
            return Some(Frame::new("Scan").child(div().child(text)).into_any_element());
        };
        let first = project.last_scanned_at.is_none();
        Some(region(scan, Shape::Rows(4), cx, |scan, cx| {
            if scan.status == ScanStatus::Failed || project.status == ProjectStatus::Failed {
                self.failed_scan(project, scan, cx)
            } else {
                self.running_scan(scan, first, cx)
            }
        }))
    }

    fn running_scan(&self, scan: &Scan, first: bool, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let open = self.steps.unwrap_or(first);
        let toggle = ghost("steps", if open { "Hide the steps" } else { "Show the steps" }).on_click(cx.listener(
            move |this, _, _, cx| {
                this.steps = Some(!open);
                cx.notify();
            },
        ));
        let now = h_flex()
            .w_full()
            .gap(theme::MD)
            .text_size(theme::CAPTION)
            .text_color(p.dim)
            .child(div().flex_1().min_w_0().truncate().child(now(scan)))
            .children(
                scan.started_at
                    .map(|at| h_flex().gap(theme::XS).child("started").child(cell::ago(at, cx))),
            );
        let progress = v_flex()
            .w_full()
            .gap(theme::SM)
            .child(Meter::new(progress(scan), Tone::Accent))
            .child(now);
        let title = if first { "First scan" } else { "Scan" };
        Frame::new(title)
            .action(toggle)
            .child(progress)
            .children(open.then(|| steps(&scan.stages, cx)))
            .into_any_element()
    }

    fn failed_scan(&self, project: &Project, scan: &Scan, cx: &mut Context<Self>) -> AnyElement {
        let why = scan.error.clone().filter(|e| !e.trim().is_empty());
        let why = why.unwrap_or_else(|| "The server gave no reason.".into());
        let after = if project.last_scanned_at.is_some() {
            " What is shown below is from the scan before."
        } else {
            ""
        };
        v_flex()
            .w_full()
            .gap(theme::LG)
            .child(note(
                Tone::Bad,
                format!("The scan did not finish. {why}{after}"),
                None,
                cx,
            ))
            .child(Frame::new("What it did").child(steps(&scan.stages, cx)))
            .into_any_element()
    }
}

/// How much is done, 0 to 1. The step that reads files counts by its files, any other as half.
fn progress(scan: &Scan) -> f64 {
    if scan.stages.is_empty() {
        return 0.;
    }
    let done = |stage: &ScanStage| match stage.status {
        StageStatus::Done | StageStatus::Skipped => 1.,
        StageStatus::Running if scan.files_total > 0 && scan.files_analyzed < scan.files_total => {
            scan.files_analyzed.max(0) as f64 / scan.files_total as f64
        }
        StageStatus::Running => 0.5,
        _ => 0.,
    };
    scan.stages.iter().map(done).sum::<f64>() / scan.stages.len() as f64
}

/// What the scan does at the moment, in a line.
fn now(scan: &Scan) -> SharedString {
    let Some(stage) = scan.stages.iter().find(|s| s.status == StageStatus::Running) else {
        return "Waiting to start".into();
    };
    if scan.files_total > 0 && scan.files_analyzed < scan.files_total {
        let files = of_all(scan.files_analyzed, scan.files_total);
        return format!("{}: {files} files", stage.label).into();
    }
    if stage.detail.is_empty() {
        stage.label.clone().into()
    } else {
        format!("{}: {}", stage.label, stage.detail).into()
    }
}

fn steps(stages: &[ScanStage], cx: &gpui::App) -> AnyElement {
    let dim = palette(cx).dim;
    let row = |stage: &ScanStage| {
        let tone = match stage.status {
            StageStatus::Done => Tone::Plain,
            StageStatus::Running => Tone::Accent,
            StageStatus::Failed => Tone::Bad,
            _ => Tone::Quiet,
        };
        h_flex()
            .w_full()
            .min_w_0()
            .h(dp(24.))
            .gap(theme::MD)
            .child(
                h_flex()
                    .flex_none()
                    .w(dp(150.))
                    .child(Status::new(stage.label.clone(), tone).busy(stage.status == StageStatus::Running)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(theme::CAPTION)
                    .text_color(dim)
                    .child(cell::text(stage.detail.clone())),
            )
    };
    v_flex().w_full().children(stages.iter().map(row)).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scan(stages: &[StageStatus], files: (i64, i64)) -> Scan {
        let stage = |status: &StageStatus| ScanStage {
            label: "Download files".into(),
            status: *status,
            ..Default::default()
        };
        Scan {
            stages: stages.iter().map(stage).collect(),
            files_analyzed: files.0,
            files_total: files.1,
            ..Default::default()
        }
    }

    #[test]
    fn progress_counts_steps_and_the_files_of_the_running_one() {
        use StageStatus::{Done, Pending, Running, Skipped};
        assert_eq!(progress(&scan(&[], (0, 0))), 0.);
        assert_eq!(progress(&scan(&[Done, Running, Pending, Pending], (50, 200))), 0.3125);
        assert_eq!(progress(&scan(&[Done, Skipped, Running, Pending], (0, 0))), 0.625);
        assert_eq!(progress(&scan(&[Done, Done], (9, 9))), 1.);
    }

    #[test]
    fn the_line_names_the_step_and_its_files() {
        use StageStatus::{Done, Pending, Running};
        assert_eq!(now(&scan(&[Pending], (0, 0))), "Waiting to start");
        assert_eq!(
            now(&scan(&[Done, Running], (312, 1204))),
            "Download files: 312 of 1,204 files"
        );
        assert_eq!(now(&scan(&[Done, Running], (9, 9))), "Download files");
    }
}
