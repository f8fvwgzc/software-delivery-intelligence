//! What an application is set to: where it comes from, where it goes, and what it does by itself.

use std::sync::Arc;

use gpui::{AnyElement, Context, IntoElement, ParentElement as _, Styled as _, div};
use gpui_component::v_flex;
use sdi_client::models::{Application, Role, SourceType};
use sdi_ui::parts::{Facts, Frame, Off as _, button, cell, ghost, open_url};
use sdi_ui::theme;
use sdi_ui::{needs, words};

use super::{ApplicationView, delete};
use crate::{editor, labels, source};

fn yes_no(on: bool, yes: &'static str, no: &'static str) -> &'static str {
    if on { yes } else { no }
}

/// The lines of a list, or nothing where there is none.
fn lines(all: &[String], cx: &Context<ApplicationView>) -> Option<AnyElement> {
    (!all.is_empty()).then(|| {
        v_flex()
            .min_w_0()
            .gap(theme::XS)
            .children(all.iter().map(|line| cell::mono(line.clone(), cx)))
            .into_any_element()
    })
}

impl ApplicationView {
    pub(super) fn settings(&self, application: &Arc<Application>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let project = self.project(cx);
        let from = &application.source;
        let repository = source::repository(from, project.as_ref());
        let repository = match self.repository(application, cx) {
            Some(url) => open_url(url, repository, cx),
            None => cell::text(repository),
        };
        let (kind, kind_words) = labels::source_type(from.r#type);
        let parameters: Vec<String> = from.helm_parameters.iter().map(|(k, v)| format!("{k}={v}")).collect();
        let is = |kind: SourceType| from.r#type.is_none() || from.r#type == Some(kind);
        let some = |text: &Option<String>| text.clone().filter(|t| !t.is_empty());
        let source = Facts::new()
            .fact("Repository", repository)
            .text(
                "Branch or tag",
                some(&from.revision).unwrap_or_else(|| "The default branch".into()),
            )
            .fact("Folder", cell::mono(some(&from.path).unwrap_or_else(|| "/".into()), cx))
            .text("Rendered as", format!("{kind}. {kind_words}"))
            .maybe(
                "Folders in it",
                (from.r#type == Some(SourceType::Directory))
                    .then(|| div().child(yes_no(from.recurse, "Read as well", "Left out"))),
            )
            .maybe(
                "Images",
                lines(&from.kustomize_images, cx).filter(|_| is(SourceType::Kustomize)),
            )
            .maybe(
                "Helm release",
                some(&from.helm_release_name)
                    .filter(|_| is(SourceType::Helm))
                    .map(|name| div().child(name)),
            )
            .maybe(
                "Value files",
                lines(&from.helm_value_files, cx).filter(|_| is(SourceType::Helm)),
            )
            .maybe("Parameters", lines(&parameters, cx).filter(|_| is(SourceType::Helm)));
        let namespace = some(&application.namespace);
        let to = Facts::new().text("Cluster", application.cluster_name.clone()).text(
            "Namespace",
            namespace.unwrap_or_else(|| "The cluster's own default".into()),
        );
        let policy = &application.sync_policy;
        let mut does = Facts::new().text(
            "New commits",
            yes_no(
                policy.automated,
                "Synced by itself, without an approval",
                "Synced when somebody asks and an approver agrees",
            ),
        );
        if policy.automated {
            let retries = if policy.retry_limit > 0 { policy.retry_limit } else { 3 };
            does = does
                .text(
                    "Changes by hand",
                    yes_no(policy.self_heal, "Undone in the cluster", "Left until the next commit"),
                )
                .text(
                    "What left Git",
                    yes_no(policy.prune, "Deleted from the cluster", "Kept in the cluster"),
                )
                .text(
                    "After a failure",
                    format!("Tries {} more", words::counted(retries, "time")),
                );
        }
        does = does.text(
            "The namespace",
            yes_no(policy.create_namespace, "Created if it is missing", "Has to exist"),
        );
        let admin = needs(Role::Admin, cx);
        let (edited, project_id) = (application.clone(), self.project.clone());
        let edit = button("edit", "Edit")
            .on_click(move |_, window, cx| {
                editor::open(project_id.clone(), Some((*edited).clone()), window, cx);
            })
            .off(admin.clone());
        let doomed = application.clone();
        let remove = ghost("delete", "Delete the application…")
            .on_click(move |_, window, cx| delete::open(doomed.clone(), window, cx))
            .off(admin);
        vec![
            Frame::new("Comes from").action(edit).child(source).into_any_element(),
            Frame::new("Goes to").child(to).into_any_element(),
            Frame::new("Does by itself").child(does).into_any_element(),
            div().w_full().flex().child(remove).into_any_element(),
        ]
    }
}
