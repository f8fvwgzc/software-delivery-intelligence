//! What states, kinds and sources are called here, and how loud each of them is.

use chrono::{DateTime, Utc};
use gpui::{AnyElement, App, IntoElement as _, SharedString};
use sdi_client::models::{DeploymentRun, DeploymentRunStatus, PipelineStage, Registry, ReleaseInspection, humanize};
use sdi_ui::parts::{Status, Tone, open_url};
use sdi_ui::words;

/// A failed step pauses the run on its execution, which offers the ways out. The run then reads
/// `failed` without an end: it is not over, it waits for somebody.
pub fn needs_attention(run: &DeploymentRun) -> bool {
    run.status == DeploymentRunStatus::Failed && run.finished_at.is_none()
}

/// It is not over: under way, waiting for an approval, or paused.
pub fn is_open(run: &DeploymentRun) -> bool {
    use DeploymentRunStatus::*;
    matches!(run.status, Pending | AwaitingApproval | Deploying | Verifying) || needs_attention(run)
}

fn run_word(run: &DeploymentRun) -> (String, Tone, bool) {
    use DeploymentRunStatus::*;
    if needs_attention(run) {
        return ("Needs attention".into(), Tone::Bad, false);
    }
    match run.status {
        Pending => ("Queued".into(), Tone::Quiet, true),
        AwaitingApproval => ("Waiting for approval".into(), Tone::Warn, false),
        Deploying | Verifying => (run.status.label(), Tone::Accent, true),
        Succeeded => ("Succeeded".into(), Tone::Good, false),
        Failed => ("Failed".into(), Tone::Bad, false),
        Cancelled => ("Cancelled".into(), Tone::Quiet, false),
        Unspecified | Unrecognized => ("Unknown".into(), Tone::Quiet, false),
    }
}

pub fn run_status(run: &DeploymentRun) -> Status {
    let (word, tone, busy) = run_word(run);
    Status::new(word, tone).busy(busy)
}

pub fn is_rollback(run: &DeploymentRun) -> bool {
    run.kind == "rollback"
}

/// The live check of a stage. Without a URL there is nothing to check.
pub fn health(health: &str) -> (&'static str, Tone) {
    match health {
        "healthy" => ("Healthy", Tone::Good),
        "unhealthy" => ("Unhealthy", Tone::Bad),
        _ => ("Not checked", Tone::Quiet),
    }
}

/// What a stage says about itself in one line: a run that is not over matters more than the health
/// of what still runs there.
pub fn stage_status(stage: &PipelineStage) -> Status {
    match &stage.last_run {
        Some(run) if is_open(run) => {
            let (word, tone, busy) = run_word(run);
            Status::new(word, tone).busy(busy)
        }
        _ if stage.current.is_none() => Status::new("Nothing deployed yet", Tone::Quiet),
        _ => {
            let (word, tone) = health(&stage.health);
            Status::new(word, tone)
        }
    }
}

/// When the release that runs in a stage went live there: the end of the run that brought it. A
/// stage whose last run was another one does not know.
pub fn live_since(stage: &PipelineStage) -> Option<DateTime<Utc>> {
    let (current, run) = (stage.current.as_ref()?, stage.last_run.as_ref()?);
    (run.release_id == current.id && run.status == DeploymentRunStatus::Succeeded)
        .then_some(run.finished_at)
        .flatten()
}

/// What created a release.
pub fn source(source: &str) -> String {
    match source {
        "pipeline" => "Build workflow".into(),
        "package" => "Registry package".into(),
        "manual" => "By hand".into(),
        other => humanize(other),
    }
}

pub fn severity_tone(severity: &str) -> Tone {
    match severity {
        "critical" | "high" => Tone::Bad,
        "medium" => Tone::Warn,
        _ => Tone::Quiet,
    }
}

/// What the last inspection of a release's image came to.
pub fn inspection(inspection: &ReleaseInspection) -> (String, Tone) {
    let severity = inspection.max_severity.as_deref().unwrap_or_default();
    match inspection.status.as_str() {
        "passed" => ("Clean".into(), Tone::Good),
        "incomplete" => ("Incomplete".into(), Tone::Warn),
        _ if severity.is_empty() => (words::counted(inspection.finding_count, "finding"), Tone::Quiet),
        _ => (
            format!("{}, {severity}", words::counted(inspection.finding_count, "finding")),
            severity_tone(severity),
        ),
    }
}

/// `ghcr.io/acme`: where a registry puts images.
pub fn registry_path(registry: &Registry) -> String {
    if registry.namespace.is_empty() {
        registry.host.clone()
    } else {
        format!("{}/{}", registry.host, registry.namespace)
    }
}

/// Addresses of environments and deployers are typed by people: only these open in the browser.
pub fn web_url(url: Option<&str>) -> Option<&str> {
    url.filter(|url| url.starts_with("https://") || url.starts_with("http://"))
}

/// `https://staging.example.com/app` is `staging.example.com`.
pub fn host_of(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    rest.split(['/', '?', '#']).next().unwrap_or(rest)
}

/// A commit that opens on GitHub, or only its letters where the repository is not known.
pub fn commit_link(sha: &str, repository: Option<&str>, cx: &App) -> AnyElement {
    let short = words::sha(sha);
    match web_url(repository) {
        Some(repository) if !sha.is_empty() => {
            let url = format!("{}/commit/{sha}", repository.trim_end_matches('/'));
            open_url(url, short, cx)
        }
        _ => short.into_any_element(),
    }
}

/// Seconds as a length of time, a dash for none.
pub fn seconds(seconds: i64) -> SharedString {
    if seconds <= 0 {
        return words::NONE.into();
    }
    words::duration(chrono::TimeDelta::seconds(seconds)).into()
}

#[cfg(test)]
mod tests {
    use sdi_client::models::Release;

    use super::*;

    fn run(status: DeploymentRunStatus, finished: bool) -> DeploymentRun {
        DeploymentRun {
            status,
            release_id: "r1".into(),
            finished_at: finished.then(Utc::now),
            ..Default::default()
        }
    }

    #[test]
    fn a_failure_without_an_end_waits_for_somebody() {
        let paused = run(DeploymentRunStatus::Failed, false);
        assert!(needs_attention(&paused) && is_open(&paused));
        assert_eq!(run_word(&paused).0, "Needs attention");
        let over = run(DeploymentRunStatus::Failed, true);
        assert!(!is_open(&over));
        assert_eq!(run_word(&over).0, "Failed");
        assert!(is_open(&run(DeploymentRunStatus::AwaitingApproval, false)));
        assert!(!is_open(&run(DeploymentRunStatus::Succeeded, true)));
    }

    #[test]
    fn a_stage_knows_since_when_only_from_the_run_that_brought_its_release() {
        let mut stage = PipelineStage {
            current: Some(Release {
                id: "r1".into(),
                ..Default::default()
            }),
            last_run: Some(run(DeploymentRunStatus::Succeeded, true)),
            ..Default::default()
        };
        assert!(live_since(&stage).is_some());
        stage.last_run = Some(DeploymentRun {
            release_id: "r2".into(),
            ..run(DeploymentRunStatus::Succeeded, true)
        });
        assert!(live_since(&stage).is_none());
        stage.last_run = Some(run(DeploymentRunStatus::Failed, true));
        assert!(live_since(&stage).is_none());
    }

    #[test]
    fn an_inspection_is_a_few_words() {
        let read = |status: &str, count, severity: Option<&str>| {
            inspection(&ReleaseInspection {
                status: status.into(),
                finding_count: count,
                max_severity: severity.map(Into::into),
                ..Default::default()
            })
        };
        assert_eq!(read("passed", 0, None), ("Clean".into(), Tone::Good));
        assert_eq!(read("findings", 1, Some("low")), ("1 finding, low".into(), Tone::Quiet));
        assert_eq!(
            read("findings", 3, Some("high")),
            ("3 findings, high".into(), Tone::Bad)
        );
        assert_eq!(read("incomplete", 0, None).1, Tone::Warn);
    }

    #[test]
    fn only_web_addresses_open() {
        assert_eq!(web_url(Some("https://a.example/x")), Some("https://a.example/x"));
        assert_eq!(web_url(Some("file:///etc/passwd")), None);
        assert_eq!(web_url(None), None);
        assert_eq!(host_of("https://a.example/x?y"), "a.example");
        assert_eq!(host_of("a.example"), "a.example");
    }
}
