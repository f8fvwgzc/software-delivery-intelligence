//! The diagrams of a project, the last changed first.

use gpui::Styled as _;
use gpui::{
    AnyElement, Context, Entity, IntoElement, ParentElement as _, Render, SharedString, Subscription, Window, div,
};
use gpui_component::button::Button;
use sdi_client::ListDiagramsQuery;
use sdi_client::models::{Diagram, Role};
use sdi_ui::parts::{
    Col, Off as _, Page, Pick, Table, TableRow, cell, empty, icon_button, menu_button, more_rows, placeholder, primary,
    region_of,
};
use sdi_ui::{Family, Fetch, Query, Route, Work, Working, go, icons, needs};

use super::actions::{self, DELETE};
use super::{generate, words};

/// How many are asked for at first, and at most.
const SHOWN: i64 = 50;
const MOST: i64 = 200;

const COLS: [Col; 5] = [
    Col::flex("Diagram", 1.6),
    Col::flex("Kind", 0.8),
    Col::flex("Source", 0.8),
    Col::fixed("Changed", 110.),
    Col::fixed("", 32.),
];

pub struct DiagramsView {
    project: SharedString,
    diagrams: Entity<Query<Vec<Diagram>>>,
    limit: i64,
    /// The one that is being deleted.
    leaving: Option<String>,
    work: Work,
    _subscription: Subscription,
}

impl Working for DiagramsView {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

fn fetch(project: &SharedString, limit: i64) -> Fetch<Vec<Diagram>> {
    let id = project.clone();
    let query = ListDiagramsQuery {
        limit: Some(limit),
        ..Default::default()
    };
    Fetch::new(format!("diagrams/{project}/{limit}"), move |api| {
        api.list_diagrams(&id, &query)
    })
    .on([Family::Diagrams])
}

fn last_changed_first(diagrams: &[Diagram]) -> Vec<&Diagram> {
    let mut diagrams: Vec<&Diagram> = diagrams.iter().collect();
    diagrams.sort_by_key(|d| std::cmp::Reverse(d.updated_at));
    diagrams
}

impl DiagramsView {
    pub fn new(project: SharedString, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let diagrams = Query::new(fetch(&project, SHOWN), cx);
        Self {
            project,
            _subscription: cx.observe(&diagrams, |_, _, cx| cx.notify()),
            diagrams,
            limit: SHOWN,
            leaving: None,
            work: Work::default(),
        }
    }

    fn new_button(&self, id: &'static str, cx: &Context<Self>) -> AnyElement {
        let project = self.project.clone();
        primary(id, "New diagram")
            .on_click(move |_, window, cx| generate::open(project.clone(), window, cx))
            .off(needs(Role::Member, cx))
    }

    fn menu(&self, diagram: &Diagram, cx: &mut Context<Self>) -> AnyElement {
        let (view, of) = (cx.weak_entity(), diagram.clone());
        let route = Route::diagram(self.project.clone(), diagram.id.clone());
        let open = Pick::new("Open", move |_, cx| go(route.clone(), cx));
        let delete = Pick::new("Delete…", move |window, cx| {
            view.update(cx, |this, cx| {
                this.leaving = Some(of.id.clone());
                actions::delete(&of, None, window, cx);
            })
            .ok();
        });
        let busy = self.work.is(DELETE) && self.leaving.as_ref() == Some(&diagram.id);
        let more: Button = icon_button(
            SharedString::from(format!("menu-{}", diagram.id)),
            icons::more(),
            "More",
        )
        .loading(busy);
        menu_button(more, vec![open, delete.danger().off(needs(Role::Member, cx))])
    }

    fn table(&self, diagrams: &[Diagram], cx: &mut Context<Self>) -> AnyElement {
        let rows: Vec<TableRow> = last_changed_first(diagrams)
            .into_iter()
            .map(|diagram| {
                TableRow::new([
                    cell::name(diagram.title.clone()),
                    cell::dim(words::kind(diagram.kind), cx),
                    cell::dim(words::source(diagram).unwrap_or("From the scan"), cx),
                    cell::ago(diagram.updated_at, cx),
                    self.menu(diagram, cx),
                ])
                .to(Route::diagram(self.project.clone(), diagram.id.clone()))
            })
            .collect();
        // The server says no total: a full answer may have older ones behind it.
        let more = (diagrams.len() as i64 >= self.limit && self.limit < MOST).then(|| {
            let show = cx.listener(|this, _, _, cx| {
                this.limit = MOST;
                let fetch = fetch(&this.project, MOST);
                this.diagrams.update(cx, |diagrams, cx| diagrams.ask(fetch, cx));
            });
            more_rows("older", "Show older ones", show, cx)
        });
        div()
            .w_full()
            .child(Table::new("diagrams", COLS).rows(rows))
            .children(more)
            .into_any_element()
    }
}

impl Render for DiagramsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = Page::new("Diagrams");
        if self.diagrams.read(cx).value().is_some_and(|d| d.is_empty()) {
            let text = "The architecture, a workflow or the tables of a database, drawn from what the last scan found.";
            let first = self.new_button("first", cx);
            let nothing = empty(icons::diagrams(), "No diagram yet", text, Some(first), cx);
            return page.fill().child(placeholder(nothing));
        }
        let query = self.diagrams.clone();
        let nothing = |_: &mut Context<Self>| div().into_any_element();
        let table = region_of(&query, 8, nothing, cx, |diagrams, cx| self.table(diagrams, cx));
        page.action(self.new_button("new", cx)).child(table)
    }
}

#[cfg(test)]
mod tests {
    use chrono::{TimeDelta, Utc};

    use super::*;

    #[test]
    fn what_was_changed_last_is_first() {
        let diagram = |id: &str, hours: i64| Diagram {
            id: id.into(),
            updated_at: Utc::now() - TimeDelta::hours(hours),
            ..Diagram::default()
        };
        let all = [diagram("a", 5), diagram("b", 1), diagram("c", 9)];
        let ids: Vec<&str> = last_changed_first(&all).iter().map(|d| d.id.as_str()).collect();
        assert_eq!(ids, ["b", "a", "c"]);
    }
}
