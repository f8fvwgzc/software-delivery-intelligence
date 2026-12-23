//! The app's own client against a real stack, through nginx when it runs behind it. CI does this
//! after `make up`; by hand:
//!
//!   SDI_LIVE_SERVER=http://localhost cargo test -p sdi-client --test live -- --ignored --nocapture
//!
//! The server must allow the development sign-in (`SDI_DEV_LOGIN=1`). `critical_path` also needs
//! `SDI_LIVE_REPO=owner/name`, a repository the server's `GITHUB_TOKEN` can read. It only reads
//! GitHub, and every run of the plan is a dry run.

use std::time::{Duration, Instant};

use sdi_client::events::{Signal, Stop};
use sdi_client::models::{
    AcceptProposalRequest, Adapter, ApprovalStatus, CancelExecutionRequest, ConnectProjectRequest,
    DecideApprovalRequest, EventType, Execution, ExecutionStatus, FaultInjection, GenerateProposalRequest,
    NegotiateRequest, ProposalKind, RejectProposalRequest, ResolveFailureRequest, ScanStatus, StartExecutionRequest,
};
use sdi_client::session::SignIn;
use sdi_client::{Client, ListApprovalsQuery, ListEventsQuery};

const FAULT: &str = "SKU_UNAVAILABLE";

/// Runs at the end, also of a test that fails, so that nothing stays open on the server.
struct Cleanup<F: FnMut()>(F);

impl<F: FnMut()> Drop for Cleanup<F> {
    fn drop(&mut self) {
        (self.0)();
    }
}

fn signed_in() -> Client {
    let server = std::env::var("SDI_LIVE_SERVER").expect("SDI_LIVE_SERVER is the server to test");
    let client = Client::new(&server).expect("SDI_LIVE_SERVER is an address");
    assert_eq!(client.health().expect("the server answers").status, "ok");
    assert!(client.me().expect_err("nobody is signed in yet").is_signed_out());
    let SignIn::Done(token) = client.sign_in().expect("the server signs in") else {
        panic!("the server has no development sign-in: set SDI_DEV_LOGIN=1 on it");
    };
    client.set_session(Some(token));
    client
}

#[test]
#[ignore = "needs a running server"]
fn signs_in_reads_and_signs_out() {
    let client = signed_in();
    let me = client.me().expect("who am I");
    let workspace = me.workspaces.first().expect("a personal workspace");
    client.set_workspace(Some(workspace.id.clone()));

    // One call into every service behind the gateway.
    client.list_projects().expect("knowledge answers");
    client.list_patterns(&Default::default()).expect("intelligence answers");
    client.list_executions(&Default::default()).expect("execution answers");
    client.list_clusters().expect("gitops answers");
    client.get_workspace(&workspace.id).expect("identity answers");
    let status = client.system_status().expect("the system page");
    assert!(!status.services.is_empty(), "the gateway knows its services");

    // The live feed opens, and stops when it is told to.
    let stop = Stop::default();
    let mut opened = false;
    client.watch_workspace(&stop, |signal| {
        opened |= matches!(signal, Signal::Open { .. });
        stop.now();
    });
    assert!(opened, "the event stream connects");

    client.logout().expect("signing out");
    assert!(
        client
            .me()
            .expect_err("the session is gone on the server too")
            .is_signed_out()
    );
}

/// Connect, scan, propose, negotiate, accept, dry run with an injected fault, resolve, succeed.
#[test]
#[ignore = "needs a running server with a GitHub token"]
fn critical_path() {
    let repo = std::env::var("SDI_LIVE_REPO").expect("SDI_LIVE_REPO=owner/name");
    let client = signed_in();
    let me = client.me().expect("who am I");
    client.set_workspace(me.workspaces.first().map(|workspace| workspace.id.clone()));

    let known = client.list_projects().expect("the projects");
    let project = match known.into_iter().find(|project| project.repo_full_name == repo) {
        Some(project) => project,
        None => client
            .connect_project(&ConnectProjectRequest { repo_full_name: repo })
            .expect("connecting the repository"),
    };

    // Connecting starts a scan by itself; scanning a known project again starts one here.
    let scan = match client.start_scan(&project.id) {
        Ok(scan) => scan.id,
        Err(_) => client
            .get_project(&project.id)
            .expect("the project")
            .last_scan_id
            .expect("a scan that is running"),
    };
    let mut last = None;
    client.watch_scan(&scan, &Stop::default(), |signal| {
        if let Signal::Item(scan) = signal {
            last = Some(scan);
        }
    });
    let scan = last.expect("the scan reports its progress");
    assert_eq!(scan.status, ScanStatus::Succeeded, "{:?}", scan.error);
    let facts = client
        .list_facts(&project.id, &Default::default())
        .expect("what was found");
    assert!(facts.len() >= 5, "only {} facts", facts.len());
    assert_eq!(client.get_maturity(&project.id).expect("the maturity").axes.len(), 8);

    let proposal = client
        .generate_proposal(&GenerateProposalRequest {
            kind: ProposalKind::Deployment,
            project_id: project.id.clone(),
            ..Default::default()
        })
        .expect("a proposal");
    let _cleanup = Cleanup(|| {
        // Refused when it is accepted, which is how a good run ends.
        let reason = "The live test stopped here".into();
        let _ = client.reject_proposal(&proposal.id, &RejectProposalRequest { reason });
    });
    decide_and_run(&client, &proposal.id);
}

fn decide_and_run(client: &Client, proposal: &str) {
    let answer = client
        .negotiate(
            proposal,
            &NegotiateRequest {
                content: "Can we use something cheaper than Kubernetes?".into(),
            },
        )
        .expect("an answer");
    assert!(answer.reply.is_some_and(|reply| !reply.content.is_empty()));
    let negotiated = client.get_proposal(proposal).expect("the proposal");
    assert!(!negotiated.constraints.is_empty(), "the question became a constraint");
    assert!(negotiated.options.iter().any(|option| !option.evidence.is_empty()));

    client
        .accept_proposal(
            proposal,
            &AcceptProposalRequest {
                adapter: Some(Adapter::Simulated),
                create_execution: Some(true),
                option_id: None,
            },
        )
        .expect("accepting it");
    let id = until(Duration::from_secs(30), "the execution to exist", || {
        client.get_proposal(proposal).expect("the proposal").execution_id
    });

    let _cleanup = Cleanup(|| {
        // Refused when it is over, which is how a good run ends.
        let reason = "The live test stopped here".into();
        let _ = client.cancel_execution(&id, &CancelExecutionRequest { reason });
    });
    run(client, &id);
}

fn run(client: &Client, id: &str) {
    let mut steps = client.get_execution(id).expect("the execution").steps;
    steps.sort_by_key(|step| step.position);
    let second = steps.get(1).expect("a plan of two steps or more").key.clone();
    client
        .start_execution(
            id,
            &StartExecutionRequest {
                fault: Some(FaultInjection {
                    code: FAULT.into(),
                    step_key: second.clone(),
                }),
            },
        )
        .expect("starting it");

    // A person's part: approve what asks, take the recommended way out of what fails.
    let mut failures = Vec::new();
    let finished = until(Duration::from_secs(180), "the dry run to finish", || {
        let execution = client.get_execution(id).expect("the execution");
        help(client, &execution, &mut failures);
        matches!(
            execution.status,
            ExecutionStatus::Succeeded | ExecutionStatus::Failed | ExecutionStatus::Cancelled
        )
        .then_some(execution)
    });
    assert_eq!(finished.status, ExecutionStatus::Succeeded);
    assert_eq!(failures.first(), Some(&(FAULT.to_owned(), second)));

    // The stream replays the whole log of a run that is over, then ends.
    let mut checkpoints = 0;
    client.watch_execution(id, 0, &Stop::default(), |signal| {
        checkpoints += usize::from(matches!(signal, Signal::Item(event) if event.r#type == EventType::Checkpoint));
    });
    assert!(checkpoints > 0, "the log has checkpoints");
    let listed = client.list_events(id, &ListEventsQuery::default()).expect("the log");
    assert_eq!(
        listed
            .iter()
            .filter(|event| event.r#type == EventType::Checkpoint)
            .count(),
        checkpoints
    );
}

fn help(client: &Client, execution: &Execution, failures: &mut Vec<(String, String)>) {
    if execution.status == ExecutionStatus::WaitingForApproval {
        let waiting = client
            .list_approvals(&ListApprovalsQuery {
                status: Some(ApprovalStatus::Pending),
                execution_id: Some(execution.id.clone()),
            })
            .expect("what waits for approval");
        for approval in waiting {
            // It may have moved on in the meantime; the next look tells.
            let _ = client.decide_approval(
                &approval.id,
                &DecideApprovalRequest {
                    approve: true,
                    ..Default::default()
                },
            );
        }
    }
    let paused = matches!(execution.status, ExecutionStatus::Paused | ExecutionStatus::Diagnosing);
    if let Some(failure) = execution.failure.as_ref().filter(|_| paused) {
        let option = failure
            .options
            .iter()
            .find(|option| option.recommended)
            .expect("a recommended way out");
        let answer = ResolveFailureRequest {
            option_id: Some(option.id.clone()),
            instruction: None,
        };
        if client.resolve_failure(&execution.id, &answer).is_ok() {
            failures.push((failure.code.clone(), failure.step_key.clone()));
        }
    }
}

fn until<T>(patience: Duration, what: &str, mut look: impl FnMut() -> Option<T>) -> T {
    let end = Instant::now() + patience;
    loop {
        if let Some(found) = look() {
            return found;
        }
        assert!(Instant::now() < end, "waited {patience:?} for {what}");
        std::thread::sleep(Duration::from_millis(700));
    }
}
