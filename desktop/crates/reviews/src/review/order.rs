//! The findings as a list: worst first, and which one comes after another.

use sdi_client::models::{Finding, FindingDecision, FindingSeverity, Review};

use crate::looks;

/// A line of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line {
    /// A severity and how many findings have it.
    Head(FindingSeverity, usize),
    /// The finding at this place of [`Review::findings`].
    Finding(usize),
}

/// The findings under their severity, worst first, otherwise as the server has them.
pub fn lines(findings: &[Finding]) -> Vec<Line> {
    let mut lines = Vec::with_capacity(findings.len() + looks::SEVERITIES.len());
    for severity in looks::SEVERITIES {
        let of_it: Vec<usize> = (0..findings.len())
            .filter(|ix| findings[*ix].severity == severity)
            .collect();
        if !of_it.is_empty() {
            lines.push(Line::Head(severity, of_it.len()));
            lines.extend(of_it.into_iter().map(Line::Finding));
        }
    }
    lines
}

fn in_order(findings: &[Finding]) -> Vec<&Finding> {
    let finding = |line| match line {
        Line::Finding(ix) => findings.get(ix),
        Line::Head(..) => None,
    };
    lines(findings).into_iter().filter_map(finding).collect()
}

/// The finding `by` places away from the one with this id; the last or first one at the ends.
pub fn neighbour(findings: &[Finding], from: Option<&str>, by: isize) -> Option<String> {
    let order = in_order(findings);
    let at = from.and_then(|id| order.iter().position(|f| f.id == id));
    let to = match at {
        Some(at) => at.saturating_add_signed(by).min(order.len().saturating_sub(1)),
        None => 0,
    };
    order.get(to).map(|f| f.id.clone())
}

/// The next finding to decide after the one with this id, from the top again after the last.
pub fn next_open(findings: &[Finding], after: Option<&str>) -> Option<String> {
    let order = in_order(findings);
    let start = after
        .and_then(|id| order.iter().position(|f| f.id == id))
        .map_or(0, |at| at + 1);
    let mut round = order[start..].iter().chain(&order[..start]);
    round.find(|f| looks::is_open(f)).map(|f| f.id.clone())
}

/// The review with a finding as the server gave it back, and the counts that follow from it.
pub fn with_finding(review: &Review, finding: Finding) -> Review {
    let mut review = review.clone();
    if let Some(old) = review.findings.iter_mut().find(|f| f.id == finding.id) {
        *old = finding;
    }
    let accepted = || {
        review
            .findings
            .iter()
            .filter(|f| f.decision == FindingDecision::Accepted)
    };
    let count = accepted().count() as i64;
    let ready = accepted().filter(|f| is_ready(f)).count() as i64;
    let open = review.findings.iter().filter(|f| looks::is_open(f)).count() as i64;
    (review.findings_accepted, review.findings_open, review.fixes_ready) = (count, open, ready);
    review
}

/// Accepted, with a replacement that no fix run carries yet: applying the fixes would commit it.
pub fn is_ready(finding: &Finding) -> bool {
    finding.decision == FindingDecision::Accepted
        && looks::is_replacement(finding)
        && finding.fix_execution_id.is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finding(id: &str, severity: FindingSeverity, decision: FindingDecision) -> Finding {
        Finding {
            id: id.into(),
            severity,
            decision,
            ..Default::default()
        }
    }

    fn findings() -> Vec<Finding> {
        use FindingDecision::*;
        use FindingSeverity::*;
        vec![
            finding("low", Low, Pending),
            finding("high1", High, Accepted),
            finding("critical", Critical, Pending),
            finding("high2", High, Pending),
        ]
    }

    #[test]
    fn the_worst_is_first_under_its_name() {
        assert_eq!(
            lines(&findings()),
            [
                Line::Head(FindingSeverity::Critical, 1),
                Line::Finding(2),
                Line::Head(FindingSeverity::High, 2),
                Line::Finding(1),
                Line::Finding(3),
                Line::Head(FindingSeverity::Low, 1),
                Line::Finding(0),
            ]
        );
        assert!(lines(&[]).is_empty());
    }

    #[test]
    fn up_and_down_stay_in_the_list() {
        let all = findings();
        let step = |from: Option<&str>, by| neighbour(&all, from, by).unwrap_or_default();
        assert_eq!(step(None, 1), "critical");
        assert_eq!(step(Some("critical"), 1), "high1");
        assert_eq!(step(Some("critical"), -1), "critical");
        assert_eq!(step(Some("low"), 1), "low");
        assert_eq!(neighbour(&[], None, 1), None);
    }

    #[test]
    fn after_a_decision_comes_the_next_open_one() {
        let mut all = findings();
        let next = |all: &[Finding], after| next_open(all, after);
        assert_eq!(next(&all, None).as_deref(), Some("critical"));
        assert_eq!(next(&all, Some("critical")).as_deref(), Some("high2"));
        assert_eq!(next(&all, Some("low")).as_deref(), Some("critical"));
        all.iter_mut().for_each(|f| f.decision = FindingDecision::Dismissed);
        assert_eq!(next(&all, Some("low")), None);
    }

    #[test]
    fn a_decision_moves_the_counts() {
        let mut fixed = finding("critical", FindingSeverity::Critical, FindingDecision::Accepted);
        (fixed.suggestion, fixed.suggestion_source) = (Some("x".into()), Some("rule".into()));
        let review = Review {
            findings: findings(),
            ..Default::default()
        };
        let after = with_finding(&review, fixed.clone());
        assert_eq!((after.findings_accepted, after.fixes_ready), (2, 1));
        fixed.fix_execution_id = Some("x1".into());
        assert_eq!(with_finding(&review, fixed).fixes_ready, 0);
    }
}
