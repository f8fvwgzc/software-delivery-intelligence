//! The Kubernetes clusters applications are deployed to. A cluster is a name and the secret with
//! its kubeconfig: what is in there is never shown.

mod draft;
pub mod form;
mod kubeconfig;
mod remove;

use gpui::{
    AnyElement, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _, Subscription, Window, div,
};
use gpui_component::h_flex;
use sdi_client::models::{Cluster, ClusterStatus, Role};
use sdi_ui::parts::{
    Col, Frame, Off as _, Page, Pick, Table, TableRow, Tag, cell, empty, icon_button, menu_button, primary, region_of,
};
use sdi_ui::theme::{self, palette};
use sdi_ui::{Family, Query, Work, Working, can, icons, needs, toast, touch, words};

use crate::{fetch, labels};
use draft::Draft;

pub struct ClustersView {
    clusters: Entity<Query<Vec<Cluster>>>,
    work: Work,
    _subscriptions: Vec<Subscription>,
}

impl Working for ClustersView {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

/// `https://10.0.0.1:6443` without what every address starts with.
fn address(server: &str) -> &str {
    server.strip_prefix("https://").unwrap_or(server).trim_end_matches('/')
}

/// A text the server may leave out or empty.
fn some(text: &Option<String>) -> Option<&str> {
    text.as_deref().filter(|text| !text.trim().is_empty())
}

fn by_name(clusters: &[Cluster]) -> Vec<&Cluster> {
    let mut all: Vec<&Cluster> = clusters.iter().collect();
    all.sort_by_key(|cluster| cluster.name.to_lowercase());
    all
}

/// What came of reaching a cluster, for a message.
fn reached(cluster: &Cluster, done: &str) -> String {
    let name = &cluster.name;
    match (cluster.status, some(&cluster.server_version), some(&cluster.message)) {
        (ClusterStatus::Connected, Some(version), _) => format!("{name} {done} Kubernetes {version} answers."),
        (ClusterStatus::Connected, None, _) => format!("{name} {done} It answers."),
        (_, _, None) => format!("{name} {done} It does not answer."),
        (_, _, Some(why)) => format!("{name} {done} It does not answer: {why}"),
    }
}

impl ClustersView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let clusters = Query::new(fetch::clusters(), cx);
        let subscriptions = vec![cx.observe(&clusters, |_, _, cx| cx.notify())];
        Self {
            clusters,
            work: Work::default(),
            _subscriptions: subscriptions,
        }
    }

    /// Saving a cluster is what reaches it: the same settings once more are a test of them.
    fn check(&mut self, cluster: &Cluster, window: &mut Window, cx: &mut Context<Self>) {
        let (id, body) = (cluster.id.clone(), Draft::of(cluster).request());
        self.act(
            format!("check-{id}"),
            move |api| api.update_cluster(&id, &body),
            |_, cluster: Cluster, window, cx| {
                touch([Family::Gitops], cx);
                let words = reached(&cluster, "was checked.");
                if cluster.status == ClusterStatus::Connected {
                    toast::ok(words, window, cx);
                } else {
                    toast::note(words, window, cx);
                }
            },
            window,
            cx,
        );
    }

    fn menu(&self, cluster: &Cluster, cx: &mut Context<Self>) -> AnyElement {
        let off = needs(Role::Admin, cx);
        let (view, checked) = (cx.weak_entity(), cluster.clone());
        let check = Pick::new("Check it now", move |window, cx| {
            view.update(cx, |this, cx| this.check(&checked, window, cx)).ok();
        });
        let edited = cluster.clone();
        let edit = Pick::new("Edit…", move |window, cx| {
            form::open(Some(edited.clone()), None, window, cx);
        });
        let removed = cluster.clone();
        let remove = Pick::new("Remove…", move |window, cx| remove::open(removed.clone(), window, cx));
        let id = format!("menu-{}", cluster.id);
        let button = icon_button(gpui::SharedString::from(id), icons::more(), "More")
            .loading(self.work.is(&format!("check-{}", cluster.id)));
        menu_button(
            button,
            vec![check.off(off.clone()), edit.off(off.clone()), remove.danger().off(off)],
        )
    }

    fn row(&self, cluster: &Cluster, cx: &mut Context<Self>) -> TableRow {
        let p = palette(cx);
        let only = (!cluster.namespaces.is_empty()).then(|| {
            Tag::new(words::counted(cluster.namespaces.len(), "namespace"))
                .tip(format!("SDI may only use {}", cluster.namespaces.join(", ")))
        });
        let name = h_flex()
            .min_w_0()
            .gap(theme::SM)
            .child(cell::name(cluster.name.clone()))
            .children(only);
        let unreachable = cluster.status == ClusterStatus::Unreachable;
        let why = some(&cluster.message).filter(|_| unreachable).map(|why| {
            div()
                .w_full()
                .min_w_0()
                .px(theme::SM)
                .pb(theme::SM)
                .text_size(theme::CAPTION)
                .text_color(p.dim)
                .child(why.to_owned())
                .into_any_element()
        });
        let version = some(&cluster.server_version).unwrap_or(words::NONE).to_owned();
        let row = TableRow::new([
            name.into_any_element(),
            labels::cluster(cluster.status).into_any_element(),
            cell::mono(some(&cluster.server).map_or(words::NONE, address).to_owned(), cx),
            cell::dim(version, cx),
            cell::text(words::number(cluster.application_count)),
            cell::maybe_ago(cluster.checked_at, cx),
            self.menu(cluster, cx),
        ])
        .below(why);
        if can(Role::Admin, cx) {
            let opened = cluster.clone();
            row.on_click(move |_, window, cx| form::open(Some(opened.clone()), None, window, cx))
        } else {
            row
        }
    }

    fn add(id: &'static str, cx: &mut Context<Self>) -> AnyElement {
        primary(id, "Add a cluster")
            .on_click(|_, window, cx| form::open(None, None, window, cx))
            .off(needs(Role::Admin, cx))
    }
}

impl Render for ClustersView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        const WIDE: [Col; 7] = [
            Col::flex("Name", 1.2),
            Col::fixed("Status", 112.),
            Col::flex("Address", 1.4),
            Col::fixed("Kubernetes", 84.),
            Col::fixed("Applications", 96.),
            Col::fixed("Checked", 96.),
            Col::fixed("", 30.).right(),
        ];
        // An address can be cut, a name cannot.
        const NARROW: [Col; 7] = [
            Col::flex("Name", 1.7),
            WIDE[1],
            Col::flex("Address", 1.),
            Col::fixed("Kubernetes", 66.),
            Col::fixed("Applications", 74.),
            Col::fixed("Checked", 78.),
            WIDE[6],
        ];
        let cols = if theme::room(window, cx) < 820. { NARROW } else { WIDE };
        let none = |cx: &mut Context<Self>| {
            let text = "Add one with its kubeconfig. SDI deploys the applications of your projects to it and keeps \
                        comparing it with Git.";
            let add = Self::add("add-first", cx);
            empty(icons::clusters(), "No clusters yet", text, Some(add), cx)
        };
        let has_any = self.clusters.read(cx).value().is_none_or(|all| !all.is_empty());
        let list = region_of(&self.clusters, 3, none, cx, |all, cx| {
            let rows: Vec<TableRow> = by_name(all).into_iter().map(|c| self.row(c, cx)).collect();
            Table::new("clusters", cols).rows(rows).into_any_element()
        });
        let page = Page::new("Clusters")
            .subtitle("The Kubernetes clusters that applications are deployed to.")
            .child(Frame::new("").flush().child(list));
        if has_any {
            page.action(Self::add("add", cx))
        } else {
            page
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_cut_to_what_differs() {
        assert_eq!(address("https://k8s.acme.test:6443/"), "k8s.acme.test:6443");
        assert_eq!(address("http://localhost:8001"), "http://localhost:8001");
        assert_eq!(address(""), "");
    }

    #[test]
    fn the_message_says_whether_the_cluster_answered() {
        let mut cluster = Cluster {
            name: "staging".into(),
            status: ClusterStatus::Connected,
            server_version: Some("v1.33.2".into()),
            ..Default::default()
        };
        assert_eq!(
            reached(&cluster, "is saved."),
            "staging is saved. Kubernetes v1.33.2 answers."
        );
        cluster.status = ClusterStatus::Unreachable;
        cluster.message = Some("connection refused".into());
        assert_eq!(
            reached(&cluster, "was checked."),
            "staging was checked. It does not answer: connection refused"
        );
    }
}
