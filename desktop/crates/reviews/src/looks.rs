//! What the states around a review are called and how they look, the same on every page of this crate.

use gpui::SharedString;
use sdi_client::models::{Finding, FindingDecision, FindingSeverity, PullRequestSummary, Review, ReviewStatus};
use sdi_ui::parts::{Status, Tag, Tone};

/// Word, tone, and whether it is under way.
fn review_look(review: &Review) -> (&'static str, Tone, bool) {
    match review.status {
        ReviewStatus::Context => ("Reading the change", Tone::Accent, true),
        ReviewStatus::Analyzing => ("Reviewing", Tone::Accent, true),
        ReviewStatus::Proposed if may_be_open(review) => ("To decide", Tone::Warn, false),
        ReviewStatus::Proposed => ("To publish", Tone::Warn, false),
        ReviewStatus::Published => ("Published", Tone::Good, false),
        ReviewStatus::Failed => ("Failed", Tone::Bad, false),
        ReviewStatus::Unspecified | ReviewStatus::Unrecognized => ("Unknown", Tone::Quiet, false),
    }
}

/// Lists come without the findings and count only the accepted ones: a dismissed one is taken for open
/// there, and the review itself tells.
fn may_be_open(review: &Review) -> bool {
    if review.findings.is_empty() {
        review.findings_total > review.findings_accepted
    } else {
        review.findings.iter().any(is_open)
    }
}

pub fn review(review: &Review) -> Status {
    let (word, tone, busy) = review_look(review);
    Status::new(word, tone).busy(busy)
}

pub fn is_running(status: ReviewStatus) -> bool {
    matches!(status, ReviewStatus::Context | ReviewStatus::Analyzing)
}

/// Worst first: the order findings are listed in.
pub const SEVERITIES: [FindingSeverity; 7] = [
    FindingSeverity::Critical,
    FindingSeverity::High,
    FindingSeverity::Medium,
    FindingSeverity::Low,
    FindingSeverity::Info,
    FindingSeverity::Unspecified,
    FindingSeverity::Unrecognized,
];

pub fn severity(severity: FindingSeverity) -> Status {
    match severity {
        FindingSeverity::Critical => Status::new("Critical", Tone::Bad),
        FindingSeverity::High => Status::new("High", Tone::Bad),
        FindingSeverity::Medium => Status::new("Medium", Tone::Warn),
        FindingSeverity::Low => Status::new("Low", Tone::Quiet),
        FindingSeverity::Info => Status::new("Info", Tone::Quiet),
        FindingSeverity::Unspecified | FindingSeverity::Unrecognized => Status::new("Not rated", Tone::Quiet),
    }
}

/// Word and tone of an advisory's severity, which is an open word of the API.
pub fn advisory_look(severity: &str) -> (String, Tone) {
    match severity {
        "critical" => ("Critical".into(), Tone::Bad),
        "high" => ("High".into(), Tone::Bad),
        "medium" => ("Medium".into(), Tone::Warn),
        "low" => ("Low".into(), Tone::Quiet),
        "unknown" | "" => ("Not rated".into(), Tone::Quiet),
        // A newer server's word.
        other => (other.to_owned(), Tone::Quiet),
    }
}

/// Nobody said yet what becomes of it.
pub fn is_open(finding: &Finding) -> bool {
    !matches!(finding.decision, FindingDecision::Accepted | FindingDecision::Dismissed)
}

/// `path:42` or `path:42-48`; only the path for a finding about a whole file.
pub fn place(path: &str, line: i64, end_line: i64) -> String {
    match line {
        ..=0 => path.to_owned(),
        _ if end_line > line => format!("{path}:{line}-{end_line}"),
        _ => format!("{path}:{line}"),
    }
}

/// The last part of a path: what fits into a list.
pub fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// The suggestion is what the lines should become, and may be committed. An example is only shown.
pub fn is_replacement(finding: &Finding) -> bool {
    finding.suggestion.is_some() && matches!(finding.suggestion_source.as_deref(), Some("rule" | "model"))
}

/// Where a pull request comes from, when that matters.
pub fn origin(pull: &PullRequestSummary) -> Vec<Tag> {
    let mut tags = Vec::new();
    if pull.is_dependabot {
        tags.push(Tag::new("Dependabot"));
    } else if pull.is_bot {
        tags.push(Tag::new("Bot").tip("Opened by a bot account"));
    }
    if pull.is_fork {
        let tip: SharedString = if pull.head_repo.is_empty() {
            "The branch is in another repository".into()
        } else {
            format!("The branch is in {}", pull.head_repo).into()
        };
        tags.push(Tag::new("Fork").tip(tip));
    }
    tags
}

/// The word for a pull request that is not simply open.
pub fn pull_state(state: &str) -> Option<&'static str> {
    match state {
        "draft" => Some("Draft"),
        "merged" => Some("Merged"),
        "closed" => Some("Closed"),
        _ => None,
    }
}

/// A review can be started: nobody reviews what is closed.
pub fn can_review(state: &str) -> bool {
    matches!(state, "open" | "draft")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_names_the_lines_it_has() {
        assert_eq!(place("a/b.rs", 0, 0), "a/b.rs");
        assert_eq!(place("a/b.rs", 7, 7), "a/b.rs:7");
        assert_eq!(place("a/b.rs", 7, 9), "a/b.rs:7-9");
        assert_eq!(file_name("a/b.rs"), "b.rs");
        assert_eq!(file_name("Dockerfile"), "Dockerfile");
    }

    #[test]
    fn a_review_is_to_publish_once_everything_is_decided() {
        let mut review = Review {
            status: ReviewStatus::Proposed,
            ..Default::default()
        };
        assert_eq!(review_look(&review).0, "To publish");
        // As a list has it: without the findings.
        review.findings_total = 1;
        assert_eq!(review_look(&review).0, "To decide");
        review.findings = vec![Finding {
            decision: FindingDecision::Dismissed,
            ..Default::default()
        }];
        assert_eq!(review_look(&review).0, "To publish");
    }

    #[test]
    fn an_example_is_never_a_replacement() {
        let finding = |source: Option<&str>| Finding {
            suggestion: Some("x".into()),
            suggestion_source: source.map(Into::into),
            ..Default::default()
        };
        assert!(is_replacement(&finding(Some("rule"))));
        assert!(is_replacement(&finding(Some("model"))));
        assert!(!is_replacement(&finding(Some("example"))));
        assert!(!is_replacement(&finding(None)));
        assert!(!is_replacement(&Finding {
            suggestion_source: Some("rule".into()),
            ..Default::default()
        }));
    }

    #[test]
    fn every_known_severity_has_its_place_in_the_list() {
        for severity in FindingSeverity::ALL {
            assert!(SEVERITIES.contains(severity), "{severity}");
        }
    }
}
