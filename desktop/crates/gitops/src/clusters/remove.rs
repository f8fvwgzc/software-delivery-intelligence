//! Forgets a cluster. Nothing in it is touched, and its secret stays.

use gpui::{AnyElement, App, AppContext as _, Context, IntoElement, Render, SharedString, Window};
use gpui_component::button::ButtonVariants as _;
use sdi_client::models::Cluster;
use sdi_ui::parts::{Off as _, button, close_dialog, danger, dialog_body, form, open_dialog};
use sdi_ui::refusal::Refusal;
use sdi_ui::theme::dp;
use sdi_ui::{Family, Work, Working, toast, touch, words};

use crate::application::paragraph;

pub fn open(cluster: Cluster, window: &mut Window, cx: &mut App) {
    let title = format!("Remove {}?", cluster.name);
    let view = cx.new(|_| RemoveDialog {
        cluster,
        refused: None,
        work: Work::default(),
    });
    open_dialog(title, dp(420.), view, window, cx);
}

struct RemoveDialog {
    cluster: Cluster,
    refused: Option<Refusal>,
    work: Work,
}

impl Working for RemoveDialog {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

/// The server refuses it while applications go there: said before it is tried.
fn used(cluster: &Cluster) -> Option<SharedString> {
    let count = cluster.application_count;
    let (go, them) = if count == 1 { ("goes", "it") } else { ("go", "them") };
    (count > 0).then(|| {
        format!(
            "{} {go} to this cluster. Delete {them} or choose another cluster for {them} first.",
            words::counted(count, "application")
        )
        .into()
    })
}

impl RemoveDialog {
    fn remove(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.cluster.id.clone();
        self.refused = None;
        cx.notify();
        self.act_or(
            "remove",
            move |api| api.delete_cluster(&id),
            |this, _, window, cx| {
                close_dialog(window, cx);
                touch([Family::Gitops], cx);
                toast::ok(format!("{} is removed", this.cluster.name), window, cx);
            },
            |this, error, _, _| this.refused = Some(Refusal::read(&error, &[])),
            window,
            cx,
        );
    }
}

impl Render for RemoveDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let why = used(&self.cluster);
        let mut fields: Vec<AnyElement> = Refusal::whole(self.refused.as_ref(), cx).into_iter().collect();
        fields.push(paragraph(
            why.clone().unwrap_or_else(|| {
                format!(
                    "SDI forgets the cluster. What runs in it keeps running, and the secret {} stays in this workspace.",
                    self.cluster.kubeconfig_secret
                )
                .into()
            }),
            cx,
        ));
        dialog_body(
            form(fields),
            [
                button("cancel", "Cancel")
                    .ghost()
                    .on_click(|_, window, cx| close_dialog(window, cx))
                    .into_any_element(),
                danger("remove", "Remove")
                    .loading(self.work.is("remove"))
                    .on_click(cx.listener(|this, _, window, cx| this.remove(window, cx)))
                    .off(why),
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cluster_in_use_says_so() {
        let mut cluster = Cluster::default();
        assert_eq!(used(&cluster), None);
        cluster.application_count = 1;
        assert!(used(&cluster).is_some_and(|why| why.starts_with("1 application goes ")));
        cluster.application_count = 3;
        assert!(used(&cluster).is_some_and(|why| why.starts_with("3 applications go ")));
    }
}
