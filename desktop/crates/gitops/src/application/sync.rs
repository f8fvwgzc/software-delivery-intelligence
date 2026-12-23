//! Asks for a sync, or for its preview only. Nothing is applied by the request itself: its
//! execution shows the change and waits for an approval.

use std::sync::Arc;

use gpui::{
    AnyElement, App, AppContext as _, Context, IntoElement, ParentElement as _, Render, Styled as _, WeakEntity,
    Window, div, relative,
};
use gpui_component::button::ButtonVariants as _;
use sdi_client::models::{Application, OperationStarted, SyncApplicationRequest, SyncStatus};
use sdi_ui::parts::{Off as _, button, close_dialog, dialog_body, form, open_dialog, primary, switch_row};
use sdi_ui::refusal::Refusal;
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{Work, Working, toast, words};

use super::{ApplicationView, What};
use crate::labels;

pub fn open(page: WeakEntity<ApplicationView>, application: Arc<Application>, window: &mut Window, cx: &mut App) {
    let title = format!("Sync {}", application.name);
    let view = cx.new(|_| SyncDialog {
        page,
        application,
        prune: false,
        preview: false,
        refused: None,
        work: Work::default(),
    });
    open_dialog(title, dp(460.), view, window, cx);
}

struct SyncDialog {
    page: WeakEntity<ApplicationView>,
    application: Arc<Application>,
    prune: bool,
    preview: bool,
    refused: Option<Refusal>,
    work: Work,
}

impl Working for SyncDialog {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

fn extraneous(application: &Application) -> usize {
    let gone = |r: &&sdi_client::models::ResourceStatus| !r.hook && r.sync_status == SyncStatus::Extraneous;
    application.resources.iter().filter(gone).count()
}

/// `1 resource`, `4 resources`.
pub fn resources(n: usize) -> String {
    words::counted(n as i64, "resource").to_string()
}

/// What there is to do, before what is done about it.
fn finding(application: &Application) -> String {
    let to = application
        .revision
        .as_deref()
        .map(crate::source::short)
        .unwrap_or_else(|| "Git".into());
    let place = labels::destination(application);
    match application.sync_status {
        SyncStatus::Synced => format!("{place} runs what {to} says already. A sync applies everything once more."),
        _ if application.out_of_sync_count > 0 => {
            let differ = if application.out_of_sync_count == 1 {
                "differs"
            } else {
                "differ"
            };
            format!(
                "{} in {place} {differ} from {to}.",
                resources(application.out_of_sync_count.max(0) as usize)
            )
        }
        _ => format!("Applies {to} to {place}."),
    }
}

impl SyncDialog {
    fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.application.id.clone();
        let body = SyncApplicationRequest {
            dry_run: Some(self.preview),
            prune: Some(self.prune),
            revision: None,
        };
        let what = if self.preview { What::Preview } else { What::Sync };
        self.refused = None;
        cx.notify();
        self.act_or(
            "start",
            move |api| api.sync_application(&id, &body),
            move |this, started: OperationStarted, window, cx| {
                this.page
                    .update(cx, |page, cx| page.requested(what, started.execution_id, cx))
                    .ok();
                close_dialog(window, cx);
                let done = if this.preview {
                    "The preview has started"
                } else {
                    "The sync is asked for"
                };
                toast::ok(done, window, cx);
            },
            |this, error, _, _| this.refused = Some(Refusal::read(&error, &[])),
            window,
            cx,
        );
    }
}

/// A paragraph of a dialog.
pub fn paragraph(text: impl Into<gpui::SharedString>, cx: &App) -> AnyElement {
    div()
        .w_full()
        .text_size(theme::BODY)
        .line_height(relative(1.5))
        .text_color(palette(cx).dim)
        .child(text.into())
        .into_any_element()
}

/// The switch that lets a sync or a rollback delete what is not in Git.
pub fn prune_row(on: bool, text: String, set: impl Fn(bool, &mut Window, &mut App) + 'static, cx: &App) -> AnyElement {
    switch_row("prune", "Delete what is not in Git", text, on, false, set, cx)
}

impl Render for SyncDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut fields: Vec<AnyElement> = Refusal::whole(self.refused.as_ref(), cx).into_iter().collect();
        fields.push(paragraph(
            format!(
                "{} An execution shows every change first, and an approver has to agree before the cluster is touched.",
                finding(&self.application)
            ),
            cx,
        ));
        let gone = extraneous(&self.application);
        let about = match gone {
            0 => "Prunes. Nothing in the cluster is left over at the moment.".to_owned(),
            n => format!(
                "Prunes. {} left Git and would be deleted from the cluster.",
                resources(n)
            ),
        };
        let view = cx.entity();
        fields.push(prune_row(
            self.prune,
            about,
            move |on, _, cx| {
                view.update(cx, |this, cx| {
                    this.prune = on;
                    cx.notify();
                });
            },
            cx,
        ));
        let view = cx.entity();
        fields.push(switch_row(
            "preview",
            "Preview only",
            "A dry run: the cluster is asked what would change, and nothing is applied. It needs no approval.",
            self.preview,
            false,
            move |on, _, cx| {
                view.update(cx, |this, cx| {
                    this.preview = on;
                    cx.notify();
                });
            },
            cx,
        ));
        let ok = if self.preview {
            "Start the preview"
        } else {
            "Ask for the sync"
        };
        dialog_body(
            form(fields),
            [
                button("cancel", "Cancel")
                    .ghost()
                    .on_click(|_, window, cx| close_dialog(window, cx))
                    .into_any_element(),
                primary("start", ok)
                    .loading(self.work.is("start"))
                    .on_click(cx.listener(|this, _, window, cx| this.start(window, cx)))
                    .off(None),
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use sdi_client::models::ResourceStatus;

    use super::*;

    #[test]
    fn the_finding_says_how_much_differs() {
        let mut application = Application {
            cluster_name: "production".into(),
            namespace: Some("shop".into()),
            revision: Some("9f3c2ab4e1d05b7788aa01c3d2f4e6a8b0c1d2e3".into()),
            sync_status: SyncStatus::OutOfSync,
            out_of_sync_count: 1,
            ..Default::default()
        };
        assert_eq!(
            finding(&application),
            "1 resource in production / shop differs from 9f3c2ab."
        );
        application.out_of_sync_count = 2;
        assert!(finding(&application).starts_with("2 resources in production / shop differ "));
        application.sync_status = SyncStatus::Synced;
        assert!(finding(&application).contains("already"));
    }

    #[test]
    fn hooks_are_never_pruned() {
        let gone = |hook| ResourceStatus {
            sync_status: SyncStatus::Extraneous,
            hook,
            ..Default::default()
        };
        let application = Application {
            resources: vec![gone(false), gone(true), ResourceStatus::default()],
            ..Default::default()
        };
        assert_eq!(extraneous(&application), 1);
    }
}
