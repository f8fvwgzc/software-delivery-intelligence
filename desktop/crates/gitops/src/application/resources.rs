//! What an application manages: what differs from Git or is not well, and under it the rest.

use gpui::{AnyElement, Context, IntoElement, ParentElement as _, Styled as _, div};
use gpui_component::{h_flex, v_flex};
use sdi_client::models::{Application, HealthStatus, ResourceStatus, Role, SyncStatus};
use sdi_ui::parts::{Col, Frame, Off as _, Table, TableRow, Tag, button, cell, empty, more_rows, search_box};
use sdi_ui::theme;
use sdi_ui::{icons, needs, words};

use super::grouping::{self, Key};
use super::{ApplicationView, look_at_settings, resource};
use crate::labels;

/// Rows at first, and more with each "Show more": an application may have thousands.
pub const AT_ONCE: usize = 100;
/// A list this short is read, not searched.
const SEARCHED: usize = 15;

impl ApplicationView {
    pub(super) fn resources(&self, application: &Application, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if application.resources.is_empty() {
            return vec![self.no_resources(application, cx)];
        }
        let typed = self.search.read(cx).value();
        let (look, fine) = grouping::split(&application.resources, &typed);
        let mut search = (application.resources.len() > SEARCHED).then(|| search_box(&self.search, cx));
        if look.is_empty() && fine.is_empty() {
            let text = "The search looks at kinds, names and namespaces.";
            let nothing = empty(icons::search(), "No resource matches", text, None, cx);
            return vec![
                Frame::new("Resources")
                    .actions(search)
                    .child(nothing)
                    .into_any_element(),
            ];
        }
        let mut frames = Vec::new();
        if !look.is_empty() {
            let shown = look.len().min(self.listed);
            let rows: Vec<TableRow> = look[..shown]
                .iter()
                .map(|r| self.look_row(application, r, cx))
                .collect();
            const COLS: [Col; 5] = [
                Col::fixed("Kind", 150.),
                Col::flex("Name", 1.),
                Col::fixed("Compared", 92.),
                Col::fixed("Health", 104.),
                Col::flex("Why", 1.3),
            ];
            let frame = Frame::new("Needs a look")
                .count(look.len() as i64)
                .hint(grouping::summary(&look))
                .actions(search.take())
                .flush()
                .child(Table::new("look", COLS).rows(rows))
                .children(self.more("more-look", look.len() - shown, cx));
            frames.push(frame.into_any_element());
        }
        if !fine.is_empty() {
            let shown = fine.len().min(self.listed);
            // The columns of the list above it, so the two read as one.
            const COLS: [Col; 5] = [
                Col::fixed("Kind", 150.),
                Col::flex("Name", 1.),
                Col::fixed("", 92.),
                Col::fixed("", 104.),
                Col::flex("", 1.3),
            ];
            let mut before = "";
            let rows: Vec<TableRow> = fine[..shown]
                .iter()
                .map(|r| {
                    // The first of a kind stands out, so the kinds can be found while scrolling.
                    let first = std::mem::replace(&mut before, &r.kind) != r.kind;
                    self.fine_row(application, r, first, cx)
                })
                .collect();
            let frame = Frame::new(if look.is_empty() { "Resources" } else { "In order" })
                .count(fine.len() as i64)
                .hint("As Git says, and nothing is wrong with them")
                .actions(search)
                .flush()
                .child(Table::new("fine", COLS).rows(rows))
                .children(self.more("more-fine", fine.len() - shown, cx));
            frames.push(frame.into_any_element());
        }
        frames
    }

    fn more(&self, id: &'static str, hidden: usize, cx: &mut Context<Self>) -> Option<AnyElement> {
        (hidden > 0).then(|| {
            let next = hidden.min(AT_ONCE);
            let words = format!("Show {next} more of {}", words::number(hidden as i64));
            let show = cx.listener(|this, _, _, cx| {
                this.listed += AT_ONCE;
                cx.notify();
            });
            more_rows(id, words, show, cx)
        })
    }

    fn row(&self, resource: &ResourceStatus, cells: Vec<AnyElement>) -> TableRow {
        let (application, key) = (self.application.clone(), Key::of(resource));
        let id = self.id.clone();
        TableRow::new(cells)
            .on_click(move |_, window, cx| resource::open(application.clone(), &id, key.clone(), window, cx))
    }

    fn look_row(&self, application: &Application, resource: &ResourceStatus, cx: &mut Context<Self>) -> TableRow {
        let sync = if resource.hook {
            div().into_any_element()
        } else {
            labels::sync(resource.sync_status).into_any_element()
        };
        // Not in the cluster is one fact: the comparison has said it.
        let said = resource.sync_status == SyncStatus::Missing;
        let health = resource
            .health_status
            .filter(|health| !(said && *health == HealthStatus::Missing))
            .map_or_else(
                || div().into_any_element(),
                |health| labels::health(health, None).into_any_element(),
            );
        let cells = vec![
            cell::text(resource.kind.clone()),
            name(application, resource, cx),
            sync,
            health,
            cell::dim(grouping::why(resource).to_owned(), cx),
        ];
        self.row(resource, cells)
    }

    fn fine_row(
        &self,
        application: &Application,
        resource: &ResourceStatus,
        first: bool,
        cx: &mut Context<Self>,
    ) -> TableRow {
        let kind = if first {
            cell::text(resource.kind.clone())
        } else {
            cell::dim(resource.kind.clone(), cx)
        };
        // The list says that they are well: only what is not simply healthy says what it is.
        let health = match resource.health_status {
            None | Some(HealthStatus::Healthy) => div().into_any_element(),
            Some(health) => labels::health(health, resource.health_message.as_deref()).into_any_element(),
        };
        let nothing = || div().into_any_element();
        let cells = vec![kind, name(application, resource, cx), nothing(), health, nothing()];
        self.row(resource, cells)
    }

    fn no_resources(&self, application: &Application, cx: &mut Context<Self>) -> AnyElement {
        let (title, text, action) = if application.reconciled_at.is_none() {
            let compare = button("compare-first", "Compare now")
                .loading(self.work.is("refresh"))
                .on_click(cx.listener(|this, _, window, cx| this.refresh(false, window, cx)))
                .off(needs(Role::Member, cx));
            (
                "Not compared yet",
                "The first comparison reads Git and the cluster. It comes by itself within a few minutes.",
                compare,
            )
        } else {
            (
                "Git has nothing here",
                "The folder rendered no resources at this commit. Check the folder and how it is rendered.",
                look_at_settings(&cx.entity()),
            )
        };
        v_flex()
            .w_full()
            .child(empty(icons::applications(), title, text, Some(action), cx))
            .into_any_element()
    }
}

/// The name, with its namespace where that is not the application's own.
fn name(application: &Application, resource: &ResourceStatus, cx: &Context<ApplicationView>) -> AnyElement {
    let elsewhere = resource
        .namespace
        .clone()
        .filter(|n| !n.is_empty() && application.namespace.as_ref() != Some(n));
    h_flex()
        .min_w_0()
        .gap(theme::SM)
        .child(cell::name(resource.name.clone()))
        .children(elsewhere.map(|namespace| cell::dim(format!("in {namespace}"), cx)))
        .children(
            resource
                .hook
                .then(|| Tag::new("Hook").tip("It runs with a sync and is no part of the state.")),
        )
        .into_any_element()
}
