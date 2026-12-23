//! What the states and kinds of the API are called here, and how they look.

use sdi_client::models::{EvidenceKind, ExecutionStatus, ProposalKind, ProposalStatus, Role, StepStatus, humanize};
use sdi_ui::parts::Tone;
pub use sdi_ui::status::{execution, is_paused, proposal};

/// The runtime that touches nothing.
pub const DRY_RUN: &str = "simulated";

/// Nothing will change any more.
pub fn is_over(status: ExecutionStatus) -> bool {
    matches!(
        status,
        ExecutionStatus::Succeeded | ExecutionStatus::Failed | ExecutionStatus::Cancelled
    )
}

/// Word, tone and whether it is under way.
pub fn step_look(status: StepStatus) -> (&'static str, Tone, bool) {
    use StepStatus::*;
    match status {
        Pending => ("Not yet", Tone::Quiet, false),
        WaitingApproval => ("Waits for approval", Tone::Warn, false),
        Ready => ("Next", Tone::Quiet, false),
        Running => ("Running", Tone::Accent, true),
        Verifying => ("Verifying", Tone::Accent, true),
        Succeeded => ("Succeeded", Tone::Good, false),
        Failed => ("Failed", Tone::Bad, false),
        Blocked => ("Blocked", Tone::Quiet, false),
        Skipped => ("Skipped", Tone::Quiet, false),
        Cancelled => ("Cancelled", Tone::Quiet, false),
        Unspecified | Unrecognized => ("Unknown", Tone::Quiet, false),
    }
}

/// It can still be talked about and decided.
pub fn is_open(status: ProposalStatus) -> bool {
    !matches!(
        status,
        ProposalStatus::Accepted | ProposalStatus::Rejected | ProposalStatus::Superseded
    )
}

pub fn proposal_kind(kind: ProposalKind) -> String {
    match kind {
        ProposalKind::CiCd => "CI/CD".into(),
        ProposalKind::Dependency => "Dependencies".into(),
        ProposalKind::Unspecified | ProposalKind::Unrecognized => "Other".into(),
        other => other.label(),
    }
}

/// The kinds that can be asked for.
pub fn proposal_kinds() -> impl Iterator<Item = ProposalKind> {
    ProposalKind::ALL
        .iter()
        .copied()
        .filter(|kind| *kind != ProposalKind::Unspecified)
}

pub fn evidence_kind(kind: EvidenceKind) -> String {
    match kind {
        EvidenceKind::Unspecified | EvidenceKind::Unrecognized => "Evidence".into(),
        other => other.label(),
    }
}

/// What an execution runs with.
pub fn runtime(adapter: &str) -> String {
    match adapter {
        DRY_RUN => "Dry run".into(),
        "github" => "GitHub".into(),
        "gitops" => "GitOps".into(),
        other => humanize(other),
    }
}

/// `BUILD_FAILED` → `Build failed`.
pub fn failure_code(code: &str) -> String {
    humanize(&code.to_ascii_lowercase())
}

/// Who has to do something comes first, then what moves by itself, then what was not started.
pub fn urgency(status: ExecutionStatus) -> u8 {
    match status {
        ExecutionStatus::WaitingForApproval => 0,
        status if is_paused(status) => 0,
        ExecutionStatus::Planning => 2,
        _ => 1,
    }
}

/// The role that starts, answers and cancels an execution: a dry run is a member's, what touches
/// Docker, GitHub or a cluster an approver's.
pub fn role_for(adapter: &str) -> Role {
    if adapter == DRY_RUN {
        Role::Member
    } else {
        Role::Approver
    }
}

#[cfg(test)]
mod tests {
    use sdi_ui::status::execution_look;

    use super::*;

    #[test]
    fn every_state_has_a_word_and_only_what_is_over_is_quiet_or_final() {
        for status in ExecutionStatus::ALL {
            let (word, _, busy) = execution_look(*status);
            assert!(!word.is_empty());
            assert!(!(busy && is_over(*status)), "{status} is over and moves");
            assert_eq!(is_paused(*status), word == "Paused on a failure");
        }
        for status in StepStatus::ALL {
            assert!(!step_look(*status).0.is_empty());
        }
    }

    #[test]
    fn a_state_of_a_newer_server_can_still_be_decided() {
        assert!(is_open(ProposalStatus::Unrecognized));
        assert!(!is_open(ProposalStatus::Superseded));
        assert_eq!(proposal_kinds().count(), ProposalKind::ALL.len() - 1);
    }

    #[test]
    fn what_waits_for_somebody_is_first() {
        use ExecutionStatus::*;
        let mut list = [Planning, Executing, Paused, Authorized, WaitingForApproval];
        list.sort_by_key(|status| urgency(*status));
        assert_eq!(list, [Paused, WaitingForApproval, Executing, Authorized, Planning]);
        assert_eq!(failure_code("BUILD_FAILED"), "Build failed");
    }

    #[test]
    fn only_a_dry_run_is_a_members() {
        assert_eq!(role_for("simulated"), Role::Member);
        for adapter in ["docker", "github", "gitops", ""] {
            assert_eq!(role_for(adapter), Role::Approver, "{adapter}");
        }
        assert_eq!(runtime("docker"), "Docker");
    }
}
