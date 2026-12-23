//! The numbers of the page that the server does not give: pure functions over the runs.

use chrono::{DateTime, TimeDelta, Utc};
use sdi_client::models::{DeploymentRun, DeploymentRunStatus, PipelineRun, RunStatus};

/// How long it took until an environment ran well again after a deployment to it had failed: the
/// middle one of all such times.
pub fn time_to_recover(runs: &[DeploymentRun]) -> Option<TimeDelta> {
    let mut finished: Vec<_> = runs.iter().filter_map(|run| Some((run.finished_at?, run))).collect();
    finished.sort_by_key(|(at, _)| *at);
    let mut times: Vec<TimeDelta> = Vec::new();
    for (ix, (failed_at, failed)) in finished.iter().enumerate() {
        if failed.status != DeploymentRunStatus::Failed {
            continue;
        }
        let same_place = |run: &DeploymentRun| run.environment_id == failed.environment_id;
        let next = finished[ix + 1..].iter().find(|(_, run)| same_place(run));
        // Failures in a row are one outage, which the last of them ends.
        let first = !finished[..ix]
            .iter()
            .rev()
            .find(|(_, run)| same_place(run))
            .is_some_and(|(_, run)| run.status == DeploymentRunStatus::Failed);
        let repaired = finished[ix + 1..]
            .iter()
            .find(|(_, run)| same_place(run) && run.status == DeploymentRunStatus::Succeeded);
        if let (true, Some(_), Some((at, _))) = (first, next, repaired) {
            times.push(*at - *failed_at);
        }
    }
    times.sort();
    times.get(times.len() / 2).copied()
}

/// Successful deployments in each of the last weeks, the oldest first. When the list was cut, only
/// the weeks it covers whole are counted, so that a missing page does not read as a quiet month.
pub fn a_week(runs: &[DeploymentRun], cut: bool, now: DateTime<Utc>) -> Vec<f64> {
    const WEEKS: i64 = 12;
    let Some(oldest) = runs.iter().map(|r| r.created_at).min() else {
        return Vec::new();
    };
    let covered = (now - oldest).num_days() / 7;
    let weeks = if cut {
        covered.min(WEEKS)
    } else {
        WEEKS.min(covered + 1)
    };
    let mut counts = vec![0.; weeks.max(0) as usize];
    for run in runs.iter().filter(|r| r.status == DeploymentRunStatus::Succeeded) {
        let ago = (now - run.created_at).num_days() / 7;
        let ix = counts.len() as i64 - 1 - ago;
        if let Some(count) = usize::try_from(ix).ok().and_then(|ix| counts.get_mut(ix)) {
            *count += 1.;
        }
    }
    counts
}

/// How long the successful builds took, the oldest first.
pub fn build_times(runs: &[PipelineRun]) -> Vec<f64> {
    let good = runs
        .iter()
        .filter(|r| r.status == RunStatus::Succeeded && r.duration_seconds > 0);
    let mut good: Vec<_> = good.collect();
    good.sort_by_key(|r| r.started_at);
    good.iter().map(|r| r.duration_seconds as f64).collect()
}

/// The middle one of some values.
pub fn middle(values: &[f64]) -> Option<f64> {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    sorted.get(sorted.len() / 2).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(minute: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(1_800_000_000 + minute * 60, 0).unwrap()
    }

    fn run(environment: &str, minute: i64, good: bool) -> DeploymentRun {
        DeploymentRun {
            environment_id: environment.into(),
            created_at: at(minute),
            finished_at: Some(at(minute)),
            status: if good {
                DeploymentRunStatus::Succeeded
            } else {
                DeploymentRunStatus::Failed
            },
            ..Default::default()
        }
    }

    #[test]
    fn an_outage_ends_with_the_next_success_in_the_same_place() {
        let runs = [run("a", 0, false), run("b", 5, true), run("a", 30, true)];
        assert_eq!(time_to_recover(&runs), Some(TimeDelta::minutes(30)));
        let twice = [run("a", 0, false), run("a", 10, false), run("a", 40, true)];
        assert_eq!(time_to_recover(&twice), Some(TimeDelta::minutes(40)));
        assert_eq!(time_to_recover(&[run("a", 0, false)]), None, "it is not over");
        assert_eq!(time_to_recover(&[run("a", 0, true)]), None);
    }

    #[test]
    fn weeks_that_were_not_read_are_not_empty_weeks() {
        let day = 24 * 60;
        let now = at(20 * day);
        let runs = [run("a", 0, true), run("a", 14 * day, true), run("a", 19 * day, true)];
        assert_eq!(a_week(&runs, false, now), [1., 0., 2.]);
        assert_eq!(a_week(&runs, true, now), [0., 2.]);
        assert!(a_week(&[], false, now).is_empty());
    }

    #[test]
    fn build_times_go_from_old_to_new() {
        let build = |minute, seconds, status| PipelineRun {
            started_at: Some(at(minute)),
            duration_seconds: seconds,
            status,
            ..Default::default()
        };
        let runs = [
            build(9, 120, RunStatus::Succeeded),
            build(5, 900, RunStatus::Failed),
            build(1, 100, RunStatus::Succeeded),
        ];
        assert_eq!(build_times(&runs), [100., 120.]);
        assert_eq!(middle(&[3., 1., 2.]), Some(2.));
        assert_eq!(middle(&[]), None);
    }
}
