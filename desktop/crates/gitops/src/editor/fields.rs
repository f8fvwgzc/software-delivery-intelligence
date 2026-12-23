//! The fields of the editor, in the order somebody decides them: what it is called and where it
//! goes, where it comes from, what it does by itself.

use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, FontWeight, IntoElement, ParentElement as _, SharedString, Styled as _, Window, div,
};
use gpui_component::h_flex;
use sdi_client::models::{Cluster, ClusterStatus, SourceType};
use sdi_ui::parts::{Field, Pick, choice, switch_row, text_area, text_input};
use sdi_ui::refusal::Refusal;
use sdi_ui::theme;

use super::Editor;
use super::draft::Draft;
use crate::{clusters, labels};

/// Two fields beside each other.
pub fn pair(left: impl IntoElement, right: impl IntoElement) -> AnyElement {
    h_flex()
        .w_full()
        .items_start()
        .gap(theme::LG)
        .child(div().flex_1().min_w_0().child(left))
        .child(div().flex_1().min_w_0().child(right))
        .into_any_element()
}

/// What the fields under it are about.
fn heading(words: &'static str) -> AnyElement {
    div()
        .w_full()
        .pt(theme::SM)
        .text_size(theme::HEADING)
        .font_weight(FontWeight::MEDIUM)
        .child(words)
        .into_any_element()
}

/// Which namespace is meant when none is typed, or which ones there are to choose from.
fn namespace_hint(cluster: Option<&Cluster>) -> String {
    let Some(cluster) = cluster else {
        return "Where resources go that name none themselves.".into();
    };
    if !cluster.namespaces.is_empty() {
        return format!("SDI may use {} there.", cluster.namespaces.join(", "));
    }
    let default = cluster.default_namespace.as_deref().filter(|n| !n.is_empty());
    format!("Empty means {}.", default.unwrap_or("default"))
}

impl Editor {
    pub(super) fn fields(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let draft = self.draft(cx);
        let mut fields: Vec<AnyElement> = Refusal::whole(self.refused.as_ref(), cx).into_iter().collect();
        fields.push(self.line("name", "Name", cx).into_any_element());
        fields.push(pair(self.cluster(&draft, cx), self.namespace(&draft, cx)));
        fields.push(heading("Comes from"));
        fields.extend(self.source(&draft, cx));
        fields.push(heading("Does by itself"));
        fields.extend(self.policy(&draft, cx));
        fields
    }

    fn line(&self, field: &'static str, label: &'static str, cx: &App) -> Field {
        let input = self.inputs.get(field).map(text_input);
        Field::new(label, div().w_full().children(input)).error(self.error(field, cx))
    }

    fn list(&self, field: &'static str, label: &'static str, cx: &App) -> Field {
        let area = self.areas.get(field).map(text_area);
        Field::new(label, div().w_full().children(area)).error(self.error(field, cx))
    }

    fn cluster(&self, draft: &Draft, cx: &mut Context<Self>) -> Field {
        let clusters = self.clusters.read(cx).value().cloned().unwrap_or_default();
        let chosen = clusters.iter().find(|c| c.id == draft.cluster);
        let words = match chosen {
            Some(cluster) => cluster.name.clone(),
            None if draft.cluster.is_empty() => "Choose a cluster".into(),
            None if self.clusters.read(cx).value().is_none() => self
                .application
                .as_ref()
                .map(|a| a.cluster_name.clone())
                .unwrap_or_default(),
            None => "A cluster that is gone".into(),
        };
        let mut picks: Vec<Pick> = clusters
            .iter()
            .map(|cluster| {
                let (view, id) = (cx.entity(), cluster.id.clone());
                let label = match cluster.status {
                    ClusterStatus::Unreachable => format!("{} (unreachable)", cluster.name),
                    _ => cluster.name.clone(),
                };
                Pick::new(label, move |_, cx| {
                    view.update(cx, |this, cx| this.change(|d| d.cluster = id.clone(), cx));
                })
                .chosen(cluster.id == draft.cluster)
            })
            .collect();
        let view = cx.entity();
        picks.push(Pick::new("Add a cluster…", move |window, cx| {
            let view = view.clone();
            let added = move |cluster: &Cluster, _: &mut Window, cx: &mut App| {
                let id = cluster.id.clone();
                view.update(cx, |this, cx| {
                    this.clusters.update(cx, |clusters, cx| clusters.refetch(cx));
                    this.change(|d| d.cluster = id, cx);
                });
            };
            clusters::form::open(None, Some(Rc::new(added)), window, cx);
        }));
        let hint = chosen
            .filter(|c| c.status == ClusterStatus::Unreachable)
            .map(|_| "It does not answer at the moment.");
        let field = Field::new("Cluster", choice("cluster", words, picks, false)).error(self.error("cluster", cx));
        match hint {
            Some(hint) => field.hint(hint),
            None => field,
        }
    }

    fn namespace(&self, draft: &Draft, cx: &App) -> Field {
        let clusters = self.clusters.read(cx).value();
        let cluster = clusters.and_then(|all| all.iter().find(|c| c.id == draft.cluster));
        self.line("namespace", "Namespace", cx)
            .optional()
            .hint(namespace_hint(cluster))
    }

    fn source(&self, draft: &Draft, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let project = self
            .projects
            .read(cx)
            .value()
            .and_then(|all| all.iter().find(|p| p.id == self.project.as_ref()).cloned());
        let own = project.map_or_else(
            || SharedString::from("Empty means the project's."),
            |p| format!("Empty means {}.", p.repo_full_name).into(),
        );
        let mut fields = vec![
            pair(
                self.line("repo", "Repository", cx).optional().hint(own),
                self.line("revision", "Branch or tag", cx)
                    .optional()
                    .hint("Empty means the default branch."),
            ),
            pair(
                self.line("path", "Folder", cx)
                    .optional()
                    .hint("Empty means the whole repository."),
                self.kind(draft, cx),
            ),
        ];
        if draft.kind == Some(SourceType::Directory) {
            fields.push(self.switch(
                "recurse",
                "Folders in it as well",
                "Reads the YAML files of every folder below it.",
                draft.recurse,
                |d, on| d.recurse = on,
                cx,
            ));
        }
        if draft.asks_for(SourceType::Kustomize) {
            let images = self
                .list("images", "Images to use instead", cx)
                .optional()
                .hint("One on each line, as name=image:tag. A deployment by SDI writes them too.");
            fields.push(images.into_any_element());
        }
        if draft.asks_for(SourceType::Helm) {
            let release = self
                .line("release", "Release name", cx)
                .optional()
                .hint("Empty means the name of the application.");
            let files = self
                .list("files", "Value files", cx)
                .optional()
                .hint("One on each line, from the folder. A later one wins.");
            let parameters = self
                .list("parameters", "Parameters", cx)
                .optional()
                .hint("One on each line, as name=value. They win over the files.");
            fields.push(release.into_any_element());
            fields.push(pair(files, parameters));
        }
        fields
    }

    fn kind(&self, draft: &Draft, cx: &mut Context<Self>) -> Field {
        const KINDS: [Option<SourceType>; 4] = [
            None,
            Some(SourceType::Directory),
            Some(SourceType::Kustomize),
            Some(SourceType::Helm),
        ];
        let picks = KINDS
            .into_iter()
            .map(|kind| {
                let view = cx.entity();
                Pick::new(labels::source_type(kind).0, move |_, cx| {
                    view.update(cx, |this, cx| this.change(|d| d.kind = kind, cx));
                })
                .chosen(kind == draft.kind)
            })
            .collect();
        let (word, about) = labels::source_type(draft.kind);
        Field::new("Rendered as", choice("kind", word, picks, false))
            .hint(about)
            .error(self.error("kind", cx))
    }

    fn policy(&self, draft: &Draft, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut fields = vec![self.switch(
            "automated",
            "Sync new commits",
            "This is the only way anything reaches the cluster without an approval.",
            draft.automated,
            |d, on| d.automated = on,
            cx,
        )];
        // The next two are about syncs that nobody asked for.
        if draft.automated {
            fields.push(self.switch(
                "self-heal",
                "Undo changes made by hand",
                "Syncs again when the cluster drifts, also without a new commit.",
                draft.self_heal,
                |d, on| d.self_heal = on,
                cx,
            ));
            fields.push(self.switch(
                "policy-prune",
                "Delete what left Git",
                "Prunes by itself. A resource that is removed in Git is deleted from the cluster.",
                draft.prune,
                |d, on| d.prune = on,
                cx,
            ));
            let retries = self
                .line("retries", "Tries after a failure", cx)
                .optional()
                .hint("From 1 to 10. Empty means 3.");
            fields.push(pair(retries, div()));
        }
        fields.push(self.switch(
            "create-namespace",
            "Create the namespace",
            "If it is missing, a sync makes it first.",
            draft.create_namespace,
            |d, on| d.create_namespace = on,
            cx,
        ));
        fields
    }

    fn switch(
        &self,
        id: &'static str,
        label: &'static str,
        text: &'static str,
        on: bool,
        set: impl Fn(&mut Draft, bool) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let view = cx.entity();
        let set = move |on: bool, _: &mut Window, cx: &mut App| {
            view.update(cx, |this, cx| this.change(|d| set(d, on), cx));
        };
        switch_row(id, label, text, on, false, set, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hint_says_which_namespace_is_meant() {
        assert!(namespace_hint(None).starts_with("Where"));
        let mut cluster = Cluster::default();
        assert_eq!(namespace_hint(Some(&cluster)), "Empty means default.");
        cluster.default_namespace = Some("apps".into());
        assert_eq!(namespace_hint(Some(&cluster)), "Empty means apps.");
        cluster.namespaces = vec!["shop".into(), "shop-staging".into()];
        assert_eq!(namespace_hint(Some(&cluster)), "SDI may use shop, shop-staging there.");
    }
}
