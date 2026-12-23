//! Deletes an application, and on demand what it runs. Its name has to be typed: there is no way
//! back, and the resources may be what customers use.

use std::sync::Arc;

use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Subscription, Window, div,
};
use gpui_component::button::ButtonVariants as _;
use gpui_component::input::{InputEvent, InputState};
use sdi_client::DeleteApplicationQuery;
use sdi_client::models::{Application, DeletedApplication};
use sdi_ui::parts::{
    Field, Off as _, button, close_dialog, danger, dialog_body, form, open_dialog, switch_row, text_input,
};
use sdi_ui::refusal::Refusal;
use sdi_ui::theme::dp;
use sdi_ui::{Family, ProjectTab, Route, Work, Working, go_instead, toast, touch, words};

use super::sync::{paragraph, resources};
use crate::labels;

pub fn open(application: Arc<Application>, window: &mut Window, cx: &mut App) {
    let title = format!("Delete {}?", application.name);
    let view = cx.new(|cx| DeleteDialog::new(application, window, cx));
    open_dialog(title, dp(460.), view, window, cx);
}

struct DeleteDialog {
    application: Arc<Application>,
    cascade: bool,
    typed: Entity<InputState>,
    refused: Option<Refusal>,
    work: Work,
    _subscription: Subscription,
}

impl Working for DeleteDialog {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

/// What was done, for a message.
fn done(name: &str, cascade: bool, deleted: i64) -> String {
    if cascade {
        format!(
            "{name} is deleted, with {} in the cluster",
            words::counted(deleted, "resource")
        )
    } else {
        format!("{name} is deleted. What it ran keeps running.")
    }
}

impl DeleteDialog {
    fn new(application: Arc<Application>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let typed = cx.new(|cx| InputState::new(window, cx));
        let _subscription = cx.subscribe(&typed, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        Self {
            application,
            cascade: false,
            typed,
            refused: None,
            work: Work::default(),
            _subscription,
        }
    }

    fn delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.application.id.clone();
        let query = DeleteApplicationQuery {
            cascade: Some(self.cascade),
        };
        self.refused = None;
        cx.notify();
        self.act_or(
            "delete",
            move |api| api.delete_application(&id, &query),
            |this, deleted: DeletedApplication, window, cx| {
                close_dialog(window, cx);
                toast::ok(
                    done(&this.application.name, this.cascade, deleted.deleted_resources),
                    window,
                    cx,
                );
                touch([Family::Gitops], cx);
                // Its page has nothing to show any more, so the way back does not lead to it.
                go_instead(
                    Route::Project {
                        id: this.application.project_id.clone().into(),
                        tab: ProjectTab::Applications,
                    },
                    cx,
                );
            },
            |this, error, _, _| this.refused = Some(Refusal::read(&error, &[])),
            window,
            cx,
        );
    }
}

impl Render for DeleteDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let name = self.application.name.clone();
        let place = labels::destination(&self.application);
        let mut fields: Vec<AnyElement> = Refusal::whole(self.refused.as_ref(), cx).into_iter().collect();
        fields.push(paragraph(
            format!(
                "SDI stops looking after it and forgets its history. What runs in {place} keeps running unless you \
                 delete it too."
            ),
            cx,
        ));
        // The first control has the focus when a dialog opens: it must not be the switch.
        fields.push(
            Field::new(format!("Type {name} to confirm"), div().child(text_input(&self.typed))).into_any_element(),
        );
        let managed = self.application.resource_count.max(0) as usize;
        let view = cx.entity();
        fields.push(switch_row(
            "cascade",
            "Delete what it runs too",
            format!(
                "Deletes its {} from {place}. This cannot be undone.",
                resources(managed)
            ),
            self.cascade,
            false,
            move |on, _, cx| {
                view.update(cx, |this, cx| {
                    this.cascade = on;
                    cx.notify();
                });
            },
            cx,
        ));
        let matches = self.typed.read(cx).value().trim() == name;
        let off: Option<SharedString> = (!matches).then(|| format!("Type {name} first").into());
        let words = if self.cascade {
            "Delete it and what it runs"
        } else {
            "Delete the application"
        };
        dialog_body(
            form(fields),
            [
                button("cancel", "Cancel")
                    .ghost()
                    .on_click(|_, window, cx| close_dialog(window, cx))
                    .into_any_element(),
                danger("delete", words)
                    .loading(self.work.is("delete"))
                    .on_click(cx.listener(|this, _, window, cx| this.delete(window, cx)))
                    .off(off),
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_message_says_what_is_left() {
        assert_eq!(done("web", true, 1), "web is deleted, with 1 resource in the cluster");
        assert!(done("web", false, 0).ends_with("keeps running."));
    }
}
