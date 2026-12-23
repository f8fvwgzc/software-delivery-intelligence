//! What the states of executions and proposals are called, and how they look. Every page that shows
//! one takes it from here, so the same state never has two names.

use sdi_client::models::{ExecutionStatus, ProposalStatus};

use crate::parts::{Status, Tone};

/// Word, tone, and whether it is under way.
pub fn execution_look(status: ExecutionStatus) -> (&'static str, Tone, bool) {
    use ExecutionStatus::*;
    match status {
        Planning => ("Not started", Tone::Quiet, false),
        WaitingForApproval => ("Waits for approval", Tone::Warn, false),
        Authorized => ("About to run", Tone::Accent, true),
        Executing => ("Running", Tone::Accent, true),
        Verifying => ("Verifying", Tone::Accent, true),
        // The diagnosis is there a moment after the pause: both wait for a person.
        Paused | Diagnosing => ("Paused on a failure", Tone::Bad, false),
        Replanning => ("Replanning", Tone::Accent, true),
        Succeeded => ("Succeeded", Tone::Good, false),
        Failed => ("Failed", Tone::Bad, false),
        Cancelled => ("Cancelled", Tone::Quiet, false),
        Unspecified | Unrecognized => ("Unknown", Tone::Quiet, false),
    }
}

pub fn execution(status: ExecutionStatus) -> Status {
    let (word, tone, busy) = execution_look(status);
    Status::new(word, tone).busy(busy)
}

/// It waits for somebody to choose how to go on after a failure.
pub fn is_paused(status: ExecutionStatus) -> bool {
    matches!(status, ExecutionStatus::Paused | ExecutionStatus::Diagnosing)
}

pub fn proposal_look(status: ProposalStatus) -> (&'static str, Tone) {
    match status {
        ProposalStatus::Proposed => ("To decide", Tone::Warn),
        ProposalStatus::Negotiating => ("In discussion", Tone::Warn),
        ProposalStatus::Accepted => ("Accepted", Tone::Good),
        ProposalStatus::Rejected => ("Rejected", Tone::Bad),
        ProposalStatus::Superseded => ("Replaced", Tone::Quiet),
        ProposalStatus::Unspecified | ProposalStatus::Unrecognized => ("Unknown", Tone::Quiet),
    }
}

pub fn proposal(status: ProposalStatus) -> Status {
    let (word, tone) = proposal_look(status);
    Status::new(word, tone)
}
