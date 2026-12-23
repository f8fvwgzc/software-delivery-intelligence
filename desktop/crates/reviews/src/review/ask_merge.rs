//! Asking for the merge: how, of which commit, and what it waits for.

use std::sync::Arc;

use gpui::{Context, Entity, IntoElement, ParentElement as _, Render, SharedString, Styled as _, Window, div};
use gpui_component::button::ButtonVariants as _;
use gpui_component::checkbox::Checkbox;
use gpui_component::{Disableable as _, v_flex};
use sdi_client::models::{MergeMethod, MergePullRequestRequest, MergeReadiness};
use sdi_ui::parts::{Field, Pick, Tone, button, choice, close_dialog, dialog_body, note, primary};
use sdi_ui::theme::{self, palette};
use sdi_ui::{Family, Query, Work, Working, toast, touch, words};

/// In the order the server prefers them, with what each leaves on the base branch.
const METHODS: [(MergeMethod, &str, &str); 3] = [
    (MergeMethod::Squash, "Squash", "One commit on the base branch."),
    (
        MergeMethod::Merge,
        "Merge commit",
        "Every commit, joined by a merge commit.",
    ),
    (
        MergeMethod::Rebase,
        "Rebase",
        "Every commit, replayed on the base branch.",
    ),
];

/// Places in [`METHODS`] of what the repository allows.
fn allowed(readiness: &MergeReadiness) -> Vec<usize> {
    let is = |method: MergeMethod| readiness.allowed_methods.iter().any(|m| m == method.as_str());
    (0..METHODS.len()).filter(|ix| is(METHODS[*ix].0)).collect()
}

pub struct AskMerge {
    readiness: Arc<MergeReadiness>,
    query: Entity<Query<MergeReadiness>>,
    /// Place in [`METHODS`]; `None` when the repository allows none this app knows.
    method: Option<usize>,
    delete_branch: bool,
    error: Option<SharedString>,
    work: Work,
}

impl Working for AskMerge {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

impl AskMerge {
    pub fn new(readiness: Arc<MergeReadiness>, query: Entity<Query<MergeReadiness>>) -> Self {
        let method = allowed(&readiness).first().copied();
        Self {
            readiness,
            query,
            method,
            delete_branch: false,
            error: None,
            work: Work::default(),
        }
    }

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(method) = self.method else { return };
        let (project, number) = (self.readiness.project_id.clone(), self.readiness.pr_number);
        let body = MergePullRequestRequest {
            method: Some(METHODS[method].0),
            delete_branch: Some(self.delete_branch && !self.readiness.is_fork),
        };
        self.error = None;
        self.act_or(
            "merge",
            move |api| api.merge_pull_request(&project, number, &body),
            move |this, result, window, cx| {
                close_dialog(window, cx);
                toast::ok(format!("The merge of #{number} waits on its execution"), window, cx);
                let readiness = MergeReadiness {
                    merge_execution_id: Some(result.execution_id),
                    ..result.readiness
                };
                this.query.update(cx, |query, cx| query.put(readiness, cx));
                touch([Family::Executions, Family::Approvals, Family::Reviews], cx);
            },
            |this, error, _, cx| {
                this.error = Some(error.to_string().into());
                // Something changed since GitHub was read.
                this.query.update(cx, |query, cx| query.refetch(cx));
            },
            window,
            cx,
        );
    }
}

impl Render for AskMerge {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let methods = allowed(&self.readiness);
        let picks = (0..METHODS.len())
            .map(|ix| {
                let this = cx.entity();
                let off = !methods.contains(&ix);
                Pick::new(METHODS[ix].1, move |_, cx| {
                    this.update(cx, |this, cx| {
                        this.method = Some(ix);
                        cx.notify();
                    });
                })
                .chosen(self.method == Some(ix))
                .off(off.then(|| "The repository does not allow it".into()))
            })
            .collect();
        let method = match self.method {
            Some(ix) => Field::new("How", choice("method", METHODS[ix].1, picks, false)).hint(METHODS[ix].2),
            None => Field::new("How", choice("method", "None", picks, true))
                .error(Some("The repository allows no way to merge that this app knows")),
        };
        let working = self.work.is("merge");
        let delete = (!self.readiness.is_fork).then(|| {
            Checkbox::new("delete")
                .label(format!("Then delete the branch {}", self.readiness.head_ref))
                .checked(self.delete_branch)
                .disabled(working)
                .on_click(cx.listener(|this, on, _, cx| {
                    this.delete_branch = *on;
                    cx.notify();
                }))
        });
        let what = format!(
            "An execution reads the pull request once more and merges exactly commit {}. The merge waits for an \
             approval, unless the workspace's policy for repo.merge_pull_request is automatic.",
            words::sha(&self.readiness.head_sha)
        );
        let safe = "If the head moved, a check failed or a conflict came up by then, it stops and merges nothing.";
        let dim = palette(cx).dim;
        let content = v_flex()
            .gap(theme::LG)
            .child(div().child(what))
            .child(method)
            .children(delete)
            .child(div().text_size(theme::CAPTION).text_color(dim).child(safe))
            .children(self.error.clone().map(|error| note(Tone::Bad, error, None, cx)));
        dialog_body(
            content,
            [
                button("keep", "Not now")
                    .ghost()
                    .on_click(|_, window, cx| close_dialog(window, cx))
                    .into_any_element(),
                primary("merge", "Ask for the merge")
                    .loading(working)
                    .disabled(self.method.is_none())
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
    fn only_what_the_repository_allows_and_squash_first() {
        let readiness = MergeReadiness {
            allowed_methods: vec!["rebase".into(), "octopus".into(), "squash".into()],
            ..Default::default()
        };
        assert_eq!(allowed(&readiness), [0, 2]);
        assert!(allowed(&MergeReadiness::default()).is_empty());
    }
}
