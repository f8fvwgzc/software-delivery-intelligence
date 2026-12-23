//! What is happening to an application, over its tabs: what was asked for here, the operation that
//! runs, or how the last one went wrong.

use gpui::{AnyElement, Context, Entity, IntoElement as _, Subscription};
use gpui_component::button::Button;
use sdi_client::models::{Application, Execution, ExecutionStatus, OperationPhase};
use sdi_ui::parts::{Tone, button, note};
use sdi_ui::{Family, Query, Route, go, people, touch, words};

use super::ApplicationView;
use crate::{fetch, labels, source};

/// What was asked for here. Until its approval the application itself knows nothing of it, and of a
/// preview it never does: its execution is watched instead.
pub struct Requested {
    what: What,
    id: String,
    execution: Entity<Query<Execution>>,
    _subscription: Subscription,
}

#[derive(Debug, Clone, PartialEq)]
pub enum What {
    Preview,
    Sync,
    /// To this commit, in short.
    Rollback(String),
}

impl What {
    fn name(&self) -> String {
        match self {
            Self::Preview => "preview".into(),
            Self::Sync => "sync".into(),
            Self::Rollback(to) => format!("rollback to {to}"),
        }
    }

    /// How far it is, by its execution. `None` once there is nothing left to say here.
    fn progress(&self, status: Option<ExecutionStatus>) -> Option<(Tone, String)> {
        use ExecutionStatus::*;
        let name = self.name();
        let quiet = |words: String| Some((Tone::Quiet, words));
        match status {
            Some(Cancelled) => quiet(format!("The {name} did not run: its execution was cancelled.")),
            Some(Failed) => Some((Tone::Bad, format!("The {name} did not run: its execution failed."))),
            Some(Paused | Diagnosing | Replanning) => {
                Some((Tone::Warn, format!("The {name} is held up. Its execution says why.")))
            }
            Some(Succeeded) if *self == Self::Preview => {
                quiet("The preview is ready. Its execution lists what a sync would change.".into())
            }
            // The application has it as its last operation.
            Some(Succeeded) => None,
            _ if *self == Self::Preview => quiet("The preview is being made. Nothing is applied.".into()),
            Some(WaitingForApproval) => quiet(format!("The {name} waits for an approval. Nothing is applied yet.")),
            _ => quiet(format!(
                "The {name} is asked for. Its execution shows the change and waits for an approval before anything is \
                 applied."
            )),
        }
    }
}

fn open_execution(id: &str) -> Button {
    let to = Route::execution(id.to_owned());
    button("execution", "Open the execution").on_click(move |_, _, cx| go(to.clone(), cx))
}

impl ApplicationView {
    pub(super) fn requested(&mut self, what: What, execution: String, cx: &mut Context<Self>) {
        let query = Query::new(fetch::execution(&execution), cx);
        self.requested = Some(Requested {
            what,
            id: execution,
            _subscription: cx.observe(&query, |_, _, cx| cx.notify()),
            execution: query,
        });
        // The execution is there now, and its approval soon.
        touch([Family::Executions, Family::Approvals], cx);
        cx.notify();
    }

    /// How far the request made here is, until the application has it as its own operation.
    fn progress(&self, application: &Application, cx: &Context<Self>) -> Option<(Tone, String)> {
        let requested = self.requested.as_ref()?;
        let last = application.operation.as_ref().and_then(|o| o.execution_id.as_ref());
        if last == Some(&requested.id) {
            return None;
        }
        let status = requested.execution.read(cx).value().map(|e| e.status);
        requested.what.progress(status)
    }

    /// Whether something is asked for that has not begun: to ask once more is not the next step.
    pub(super) fn waits(&self, application: &Application, cx: &Context<Self>) -> bool {
        let ended = |status: ExecutionStatus| {
            matches!(
                status,
                ExecutionStatus::Succeeded | ExecutionStatus::Failed | ExecutionStatus::Cancelled
            )
        };
        self.requested.as_ref().is_some_and(|requested| {
            let status = requested.execution.read(cx).value().map(|e| e.status);
            requested.what != What::Preview && !status.is_some_and(ended) && self.progress(application, cx).is_some()
        })
    }

    pub(super) fn operation(&self, application: &Application, cx: &mut Context<Self>) -> Option<AnyElement> {
        if let Some(operation) = labels::running(application) {
            let by = match operation.initiated_by.as_str() {
                "system" => "its sync policy".into(),
                who => people::name(who, cx),
            };
            let to = operation.revision.as_deref().map(source::short).unwrap_or_default();
            let mut text = format!(
                "{} {to}, started {} by {by}.",
                labels::doing(operation),
                words::ago(operation.started_at),
            );
            if let Some(message) = operation.message.as_deref().filter(|m| !m.is_empty()) {
                text = format!("{text} {message}");
            }
            let open = operation.execution_id.as_deref().map(open_execution);
            return Some(note(Tone::Quiet, text, open.map(|b| b.into_any_element()), cx));
        }
        if let (Some((tone, text)), Some(requested)) = (self.progress(application, cx), &self.requested) {
            return Some(note(
                tone,
                text,
                Some(open_execution(&requested.id).into_any_element()),
                cx,
            ));
        }
        let failed = application
            .operation
            .as_ref()
            .filter(|o| matches!(o.phase, OperationPhase::Failed | OperationPhase::Error))?;
        let when = failed.finished_at.map(words::ago).unwrap_or_default();
        let why = failed.message.clone().unwrap_or_default();
        let text = format!("The last {} failed {when}. {why}", labels::noun(failed.kind));
        let open = failed.execution_id.as_deref().map(open_execution);
        Some(note(Tone::Bad, text, open.map(|b| b.into_any_element()), cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_is_followed_until_the_application_has_it() {
        let words = |what: &What, status| what.progress(status).map(|(_, words)| words).unwrap_or_default();
        assert!(words(&What::Sync, None).contains("asked for"));
        assert!(words(&What::Sync, Some(ExecutionStatus::WaitingForApproval)).contains("waits for an approval"));
        assert_eq!(What::Sync.progress(Some(ExecutionStatus::Succeeded)), None);
        let back = What::Rollback("91ac55e".into());
        assert!(words(&back, Some(ExecutionStatus::Cancelled)).starts_with("The rollback to 91ac55e did not run"));
    }

    #[test]
    fn a_preview_never_waits_for_an_approval() {
        for status in [None, Some(ExecutionStatus::Executing), Some(ExecutionStatus::Succeeded)] {
            let words = What::Preview
                .progress(status)
                .map(|(_, words)| words)
                .unwrap_or_default();
            assert!(words.contains("preview") && !words.contains("approval"), "{words}");
        }
    }
}
