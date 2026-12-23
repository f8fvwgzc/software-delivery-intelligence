//! The two decisions about a proposal: accept an option and say what happens with its plan, or reject
//! it and say why.

use gpui::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString, Styled as _, Window, div,
};
use gpui_component::button::ButtonVariants as _;
use gpui_component::input::TextareaState;
use gpui_component::{Disableable as _, v_flex};
use sdi_client::models::{
    AcceptProposalRequest, Adapter, OpenPullRequestRequest, Proposal, ProposalOption, RejectProposalRequest, Role,
};
use sdi_ui::parts::{Field, Tone, button, close_dialog, danger, dialog_body, note, primary, text_area};
use sdi_ui::theme;
use sdi_ui::{Route, Work, Working, go, needs, toast, words};

use super::ProposalView;
use crate::ways::{Way, ways};

/// What happens with the plan of an accepted option.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum How {
    DryRun,
    Docker,
    PullRequest,
    Later,
}

impl How {
    const ALL: [Self; 4] = [Self::DryRun, Self::Docker, Self::PullRequest, Self::Later];

    /// What touches Docker or GitHub is an approver's.
    fn role(self) -> Role {
        match self {
            Self::DryRun | Self::Later => Role::Member,
            Self::Docker | Self::PullRequest => Role::Approver,
        }
    }

    fn words(self, files: i64) -> (&'static str, String) {
        match self {
            Self::DryRun => (
                "Rehearse the plan",
                "Creates a dry run: every step goes through its checks and approvals, and nothing is touched.".into(),
            ),
            Self::Docker => (
                "Build and run it with Docker",
                "Creates an execution that builds the image and starts it on the server's Docker.".into(),
            ),
            Self::PullRequest => (
                "Open a pull request",
                format!(
                    "Creates an execution that commits {} to a new branch and opens a pull request.",
                    words::counted(files, "file")
                ),
            ),
            Self::Later => (
                "Only record the decision",
                "Nothing is created. An execution can be made later from the executions.".into(),
            ),
        }
    }

    /// Why this cannot be chosen for an option with so many files.
    fn off(self, files: i64) -> Option<SharedString> {
        (self == Self::PullRequest && files == 0)
            .then(|| "This option has no files, so there is nothing to commit".into())
    }

    fn verb(self) -> &'static str {
        match self {
            Self::PullRequest => "Accept and open it",
            _ => "Accept",
        }
    }
}

pub struct Accept {
    page: Entity<ProposalView>,
    proposal: String,
    option: ProposalOption,
    recommended: bool,
    how: How,
    error: Option<SharedString>,
    work: Work,
}

impl Working for Accept {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

impl Accept {
    pub fn new(page: Entity<ProposalView>, proposal: &Proposal, option: ProposalOption) -> Self {
        Self {
            page,
            proposal: proposal.id.clone(),
            recommended: option.id == proposal.recommended_option_id,
            option,
            how: How::DryRun,
            error: None,
            work: Work::default(),
        }
    }

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.error = None;
        let (id, option_id, how) = (self.proposal.clone(), Some(self.option.id.clone()), self.how);
        self.act_or(
            "accept",
            move |api| {
                let adapter = match how {
                    How::PullRequest => return api.open_pull_request(&id, &OpenPullRequestRequest { option_id }),
                    How::DryRun => Some(Adapter::Simulated),
                    How::Docker => Some(Adapter::Docker),
                    How::Later => None,
                };
                let body = AcceptProposalRequest {
                    option_id,
                    create_execution: Some(adapter.is_some()),
                    adapter,
                };
                api.accept_proposal(&id, &body)
            },
            |this, accepted, window, cx| {
                close_dialog(window, cx);
                let execution = accepted.execution_id.clone();
                this.page.update(cx, |page, cx| page.decided(accepted, cx));
                match execution {
                    // It waits for its start: that is the next thing to do.
                    Some(execution) => {
                        toast::ok("Accepted. Start the execution when you are ready.", window, cx);
                        go(Route::execution(execution), cx);
                    }
                    None => toast::ok("Accepted and recorded as a decision.", window, cx),
                }
            },
            |this, error, _, _| this.error = Some(error.to_string().into()),
            window,
            cx,
        );
    }
}

impl Render for Accept {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let files = self.option.artifact_count;
        let choices: Vec<Way> = How::ALL
            .iter()
            .map(|how| {
                let (label, text) = how.words(files);
                Way::new(label, text).off(how.off(files).or_else(|| needs(how.role(), cx)))
            })
            .collect();
        let chosen = How::ALL.iter().position(|how| *how == self.how);
        let view = cx.entity().downgrade();
        let pick = move |ix: usize, _: &mut Window, cx: &mut gpui::App| {
            view.update(cx, |this, cx| {
                this.how = How::ALL.get(ix).copied().unwrap_or(How::DryRun);
                cx.notify();
            })
            .ok();
        };
        let about = if self.recommended {
            "This is the recommended option. Accepting it is recorded as a decision of the project."
        } else {
            "This is not the option that is recommended. Accepting it is recorded as a decision of the project."
        };
        let content = v_flex()
            .gap(theme::SM)
            .child(div().child(about))
            .child(ways("how", choices, chosen, pick, cx))
            .children(self.error.clone().map(|error| note(Tone::Bad, error, None, cx)));
        dialog_body(
            content,
            [
                button("cancel", "Cancel")
                    .ghost()
                    .on_click(|_, window, cx| close_dialog(window, cx))
                    .into_any_element(),
                primary("accept", self.how.verb())
                    .loading(self.work.is("accept"))
                    .on_click(cx.listener(|this, _, window, cx| this.send(window, cx)))
                    .into_any_element(),
            ],
        )
    }
}

/// Asks why: the reason stays with the proposal.
pub struct Reject {
    page: Entity<ProposalView>,
    proposal: String,
    reason: Entity<TextareaState>,
    error: Option<SharedString>,
    work: Work,
    _subscription: gpui::Subscription,
}

impl Working for Reject {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

impl Reject {
    pub fn new(page: Entity<ProposalView>, proposal: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let reason = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(3)
                .placeholder("We do not deploy this quarter")
        });
        let subscription = cx.observe(&reason, |_, _, cx| cx.notify());
        Self {
            page,
            proposal,
            reason,
            error: None,
            work: Work::default(),
            _subscription: subscription,
        }
    }

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let reason = self.reason.read(cx).value().trim().to_owned();
        if reason.is_empty() {
            return;
        }
        let id = self.proposal.clone();
        self.act_or(
            "reject",
            move |api| api.reject_proposal(&id, &RejectProposalRequest { reason }),
            |this, rejected, window, cx| {
                close_dialog(window, cx);
                this.page.update(cx, |page, cx| page.decided(rejected, cx));
                toast::ok("Rejected", window, cx);
            },
            |this, error, _, _| this.error = Some(error.to_string().into()),
            window,
            cx,
        );
    }
}

impl Render for Reject {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let empty = self.reason.read(cx).value().trim().is_empty();
        let content = v_flex()
            .gap(theme::LG)
            .child(div().child("No option can be accepted afterwards. The conversation stays readable."))
            .child(Field::new("Why", text_area(&self.reason)).error(self.error.clone()));
        dialog_body(
            content,
            [
                button("keep", "Keep it")
                    .ghost()
                    .on_click(|_, window, cx| close_dialog(window, cx))
                    .into_any_element(),
                danger("reject", "Reject")
                    .disabled(empty)
                    .loading(self.work.is("reject"))
                    .on_click(cx.listener(|this, _, window, cx| this.send(window, cx)))
                    .into_any_element(),
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_touches_something_is_an_approvers() {
        assert_eq!(How::DryRun.role(), Role::Member);
        assert_eq!(How::Later.role(), Role::Member);
        assert_eq!(How::Docker.role(), Role::Approver);
        assert_eq!(How::PullRequest.role(), Role::Approver);
    }

    #[test]
    fn a_pull_request_needs_files() {
        assert!(How::PullRequest.off(0).is_some());
        assert!(How::PullRequest.off(3).is_none());
        assert!(How::Docker.off(0).is_none());
    }
}
