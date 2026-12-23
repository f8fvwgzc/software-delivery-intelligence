//! Asks to go back to an earlier sync: the same way as a sync, with a preview and an approval.

use gpui::{
    AnyElement, App, AppContext as _, Context, IntoElement, ParentElement as _, Render, Styled as _, WeakEntity,
    Window, div,
};
use gpui_component::button::ButtonVariants as _;
use sdi_client::models::{Application, HistoryEntry, OperationStarted, RollbackApplicationRequest};
use sdi_ui::parts::{Facts, Off as _, button, cell, close_dialog, dialog_body, form, open_dialog, primary};
use sdi_ui::refusal::Refusal;
use sdi_ui::theme::dp;
use sdi_ui::{Work, Working, toast};

use super::sync::{paragraph, prune_row};
use super::{ApplicationView, What};
use crate::{labels, source};

pub fn open(
    page: WeakEntity<ApplicationView>,
    application: &Application,
    entry: HistoryEntry,
    window: &mut Window,
    cx: &mut App,
) {
    let commit = source::short(&entry.revision);
    let title = format!("Roll back {}", application.name);
    let view = cx.new(|_| RollbackDialog {
        page,
        place: labels::destination(application),
        now: application.synced_revision.as_deref().map(source::short),
        commit,
        entry,
        prune: false,
        refused: None,
        work: Work::default(),
    });
    open_dialog(title, dp(480.), view, window, cx);
}

struct RollbackDialog {
    page: WeakEntity<ApplicationView>,
    place: String,
    now: Option<String>,
    commit: String,
    entry: HistoryEntry,
    prune: bool,
    refused: Option<Refusal>,
    work: Work,
}

impl Working for RollbackDialog {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

impl RollbackDialog {
    fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.entry.application_id.clone();
        let body = RollbackApplicationRequest {
            history_id: self.entry.id.clone(),
            prune: Some(self.prune),
        };
        self.refused = None;
        cx.notify();
        self.act_or(
            "start",
            move |api| api.rollback_application(&id, &body),
            |this, started: OperationStarted, window, cx| {
                let what = What::Rollback(this.commit.clone());
                this.page
                    .update(cx, |page, cx| page.requested(what, started.execution_id, cx))
                    .ok();
                close_dialog(window, cx);
                toast::ok("The rollback is asked for", window, cx);
            },
            |this, error, _, _| this.refused = Some(Refusal::read(&error, &[])),
            window,
            cx,
        );
    }
}

impl Render for RollbackDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut fields: Vec<AnyElement> = Refusal::whole(self.refused.as_ref(), cx).into_iter().collect();
        fields.push(paragraph(
            format!(
                "Applies the state {} had after this sync. An execution shows every change first, and an approver has \
                 to agree before the cluster is touched. Git stays as it is, so the application is out of sync \
                 afterwards.",
                self.place
            ),
            cx,
        ));
        let with = source::overrides(&self.entry.source).map(|(short, _)| short);
        fields.push(
            Facts::new()
                .maybe("Runs now", self.now.clone().map(|now| cell::mono(now, cx)))
                .fact("Back to", cell::mono(self.commit.clone(), cx))
                .fact("Synced", cell::ago(self.entry.finished_at, cx))
                .maybe("With", with.map(|with| div().min_w_0().child(cell::mono(with, cx))))
                .into_any_element(),
        );
        let view = cx.entity();
        fields.push(prune_row(
            self.prune,
            "Prunes. What was added after this sync is deleted; otherwise it keeps running.".into(),
            move |on, _, cx| {
                view.update(cx, |this, cx| {
                    this.prune = on;
                    cx.notify();
                });
            },
            cx,
        ));
        fields.push(paragraph(
            "The preview is made with today's settings. If the folder, images or parameters changed since then, it shows \
             more than the rollback does.",
            cx,
        ));
        dialog_body(
            form(fields),
            [
                button("cancel", "Cancel")
                    .ghost()
                    .on_click(|_, window, cx| close_dialog(window, cx))
                    .into_any_element(),
                primary("start", "Ask for the rollback")
                    .loading(self.work.is("start"))
                    .on_click(cx.listener(|this, _, window, cx| this.start(window, cx)))
                    .off(None),
            ],
        )
    }
}
