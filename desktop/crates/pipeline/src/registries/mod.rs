//! The container registries of the workspace: where built images go, and where a deployment looks
//! them up before it deploys.

mod draft;
mod form;

use std::cmp::Reverse;

use gpui::{AnyElement, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _, Subscription, Window};
use gpui_component::h_flex;
use sdi_client::models::{Registry, Role};
use sdi_ui::parts::{Col, Frame, Off as _, Page, Table, TableRow, Tag, cell, empty, primary, region_of};
use sdi_ui::{Query, can, icons, needs, theme};

use crate::fetch;
use crate::labels::registry_path;
use draft::{auth_label, kind};

pub struct Registries {
    registries: Entity<Query<Vec<Registry>>>,
    _subscriptions: Vec<Subscription>,
}

/// The default first, then by name.
fn sorted(registries: &[Registry]) -> Vec<Registry> {
    let mut all = registries.to_vec();
    all.sort_by_key(|r| (Reverse(r.is_default), r.name.to_lowercase()));
    all
}

impl Registries {
    pub fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        let registries = Query::new(fetch::registries(), cx);
        let subscriptions = vec![cx.observe(&registries, |_, _, cx| cx.notify())];
        Self {
            registries,
            _subscriptions: subscriptions,
        }
    }

    fn add(&self, id: &'static str, cx: &mut Context<Self>) -> AnyElement {
        let list = self.registries.clone();
        primary(id, "Add a registry")
            .on_click(move |_, window, cx| form::open(list.clone(), None, window, cx))
            .off(needs(Role::Admin, cx))
    }

    fn row(&self, registry: &Registry, editable: bool, cx: &mut Context<Self>) -> TableRow {
        let name = h_flex()
            .min_w_0()
            .gap(theme::SM)
            .child(cell::name(registry.name.clone()))
            .children(registry.is_default.then(|| {
                Tag::new("default").tip("Images of every project go here unless an environment names another one.")
            }));
        let row = TableRow::new([
            name.into_any_element(),
            cell::text(kind(&registry.kind).label),
            cell::mono(registry_path(registry), cx),
            cell::dim(auth_label(&registry.auth), cx),
        ]);
        if !editable {
            return row;
        }
        let (list, opened) = (self.registries.clone(), registry.clone());
        row.on_click(move |_, window, cx| form::open(list.clone(), Some(opened.clone()), window, cx))
    }
}

impl Render for Registries {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        const COLS: [Col; 4] = [
            Col::flex("Name", 1.2),
            Col::fixed("Kind", 160.),
            Col::flex("Images go to", 1.4),
            Col::fixed("Signs in with", 110.),
        ];
        let none = |cx: &mut Context<Self>| {
            let text =
                "The GitHub Container Registry needs no credentials. Or add the one that has your images already.";
            let add = self.add("add-first", cx);
            empty(icons::registries(), "No registries yet", text, Some(add), cx)
        };
        let has_any = self.registries.read(cx).value().is_none_or(|all| !all.is_empty());
        let list = region_of(&self.registries, 4, none, cx, |all, cx| {
            let editable = can(Role::Admin, cx);
            let rows: Vec<TableRow> = sorted(all).iter().map(|r| self.row(r, editable, cx)).collect();
            Table::new("registries", COLS).rows(rows).into_any_element()
        });
        let page = Page::new("Registries")
            .subtitle("Where built images are pushed, and where a deployment looks them up.")
            .child(Frame::new("").flush().child(list));
        if has_any {
            let add = self.add("add", cx);
            page.action(add)
        } else {
            page
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_comes_first() {
        let of = |name: &str, is_default| Registry {
            name: name.into(),
            is_default,
            ..Default::default()
        };
        let sorted = sorted(&[of("b", false), of("z", true), of("A", false)]);
        assert_eq!(
            sorted.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(),
            ["z", "A", "b"]
        );
    }
}
