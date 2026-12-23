//! The applications of a project: what each cluster should run, and whether it does.

use gpui::{
    AnyElement, Context, Entity, IntoElement, ParentElement as _, Render, SharedString, Styled as _, Subscription,
    Window, div,
};
use gpui_component::h_flex;
use sdi_client::models::{Application, Role};
use sdi_ui::parts::{Col, Frame, Off as _, Page, Table, TableRow, Tag, cell, empty, primary, region_of};
use sdi_ui::theme::{self, palette};
use sdi_ui::{Query, Route, icons, needs};

use crate::{editor, fetch, labels, source};

pub struct ApplicationsView {
    project: SharedString,
    applications: Entity<Query<Vec<Application>>>,
    _subscriptions: Vec<Subscription>,
}

fn by_name(applications: &[Application]) -> Vec<&Application> {
    let mut all: Vec<&Application> = applications.iter().collect();
    all.sort_by_key(|application| application.name.to_lowercase());
    all
}

/// The folder of the repository, said even when it is the whole of it.
fn folder(application: &Application) -> String {
    let source = &application.source;
    let path = source.path.as_deref().filter(|path| !path.is_empty()).unwrap_or("/");
    match &source.repo {
        Some(repo) if !repo.is_empty() => format!("{repo}: {path}"),
        _ => path.to_owned(),
    }
}

impl ApplicationsView {
    pub fn new(project: SharedString, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let applications = Query::new(fetch::applications(&project), cx);
        let subscriptions = vec![cx.observe(&applications, |_, _, cx| cx.notify())];
        Self {
            project,
            applications,
            _subscriptions: subscriptions,
        }
    }

    fn add(&self, id: &'static str, cx: &mut Context<Self>) -> AnyElement {
        let project = self.project.clone();
        primary(id, "New application")
            .on_click(move |_, window, cx| editor::open(project.clone(), None, window, cx))
            .off(needs(Role::Admin, cx))
    }

    fn row(&self, application: &Application, cx: &mut Context<Self>) -> TableRow {
        let p = palette(cx);
        let name = h_flex()
            .min_w_0()
            .gap(theme::SM)
            .child(cell::name(application.name.clone()))
            .children(labels::automation(&application.sync_policy).map(|words| Tag::new("Auto").tip(words)));
        let state = h_flex()
            .min_w_0()
            .gap(theme::ICON_GAP)
            .child(labels::state(application))
            .children(
                labels::differing(application)
                    .filter(|_| labels::running(application).is_none())
                    .map(|words| div().flex_none().text_color(p.dim).child(words)),
            );
        // Why the states may be old: the list has the first reason only.
        let why = application.conditions.first().map(|why| {
            h_flex()
                .w_full()
                .min_w_0()
                .px(theme::SM)
                .pb(theme::SM)
                .gap(theme::ICON_GAP)
                .text_size(theme::CAPTION)
                .text_color(p.dim)
                .child(icons::alert().size(theme::ICON_INLINE).flex_none().text_color(p.warn))
                .child(cell::text(why.clone()))
                .into_any_element()
        });
        let revision = application.revision.as_deref().map(source::short);
        TableRow::new([
            name.into_any_element(),
            state.into_any_element(),
            labels::health(application.health_status, application.health_message.as_deref()).into_any_element(),
            cell::dim(labels::destination(application), cx),
            cell::mono(folder(application), cx),
            match revision {
                Some(revision) => cell::mono(revision, cx),
                None => cell::dim("Not yet", cx),
            },
        ])
        .below(why)
        .to(Route::application(
            application.project_id.clone(),
            application.id.clone(),
        ))
    }
}

impl Render for ApplicationsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        const WIDE: [Col; 6] = [
            Col::flex("Application", 1.5),
            Col::fixed("Compared with Git", 140.),
            Col::fixed("Health", 104.),
            Col::flex("Goes to", 1.2),
            Col::flex("From", 1.5),
            Col::fixed("Commit", 62.),
        ];
        // The commit and the folder are on the application's own page as well.
        const NARROW: [Col; 4] = [WIDE[0], WIDE[1], WIDE[2], WIDE[3]];
        let cols: &[Col] = if theme::room(window, cx) < 820. { &NARROW } else { &WIDE };
        let none = |cx: &mut Context<Self>| {
            let text = "An application is a folder of Kubernetes manifests in Git and a place in a cluster. SDI compares \
                        the two, and syncs them when you ask.";
            let add = self.add("add-first", cx);
            empty(icons::applications(), "No applications yet", text, Some(add), cx)
        };
        let has_any = self.applications.read(cx).value().is_none_or(|all| !all.is_empty());
        let list = region_of(&self.applications, 4, none, cx, |all, cx| {
            let rows: Vec<TableRow> = by_name(all).into_iter().map(|a| self.row(a, cx)).collect();
            Table::new("applications", cols.iter().copied())
                .rows(rows)
                .into_any_element()
        });
        let page = Page::new("Applications")
            .subtitle("What the clusters should run, as Git says, and whether they do.")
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
    use sdi_client::models::ApplicationSource;

    use super::*;

    #[test]
    fn applications_are_in_order_and_say_where_they_come_from() {
        let of = |name: &str, path: Option<&str>, repo: Option<&str>| Application {
            name: name.into(),
            source: ApplicationSource {
                path: path.map(Into::into),
                repo: repo.map(Into::into),
                ..Default::default()
            },
            ..Default::default()
        };
        let all = [
            of("web", Some("deploy/web"), None),
            of("Api", None, None),
            of("jobs", Some("jobs"), Some("acme/infra")),
        ];
        let sorted = by_name(&all);
        assert_eq!(
            sorted.iter().map(|a| folder(a)).collect::<Vec<_>>(),
            ["/", "acme/infra: jobs", "deploy/web"]
        );
    }
}
