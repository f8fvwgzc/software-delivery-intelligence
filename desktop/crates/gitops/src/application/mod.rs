//! One application: whether the cluster runs what Git says, and what to do when it does not.

mod delete;
mod grouping;
mod history;
mod manifests;
mod notices;
mod resource;
mod resources;
mod rollback;
mod settings;
mod sync;

pub use sync::paragraph;

use std::sync::Arc;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
};
use gpui_component::h_flex;
use gpui_component::input::{InputEvent, InputState};
use sdi_client::models::{Application, HealthStatus, Project, RefreshApplicationRequest, Role, SyncStatus};
use sdi_ui::parts::{Off as _, Page, Shape, Tone, button, cell, note, primary, region, tabs, tip};
use sdi_ui::theme;
use sdi_ui::{Family, Query, Work, Working, icons, needs, toast, touch};

use crate::{fetch, labels, source};
use history::HistoryView;
use manifests::ManifestsView;
use notices::Requested;
pub use notices::What;

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Resources,
    Manifests,
    History,
    Settings,
}

const TABS: [(Tab, &str); 4] = [
    (Tab::Resources, "Resources"),
    (Tab::Manifests, "Manifests"),
    (Tab::History, "History"),
    (Tab::Settings, "Settings"),
];

pub struct ApplicationView {
    application: Entity<Query<Application>>,
    projects: Entity<Query<Vec<Project>>>,
    tab: Tab,
    /// The two tabs that ask the server something of their own, from when they are opened.
    manifests: Option<Entity<ManifestsView>>,
    history: Option<Entity<HistoryView>>,
    search: Entity<InputState>,
    /// Resources that are listed of those in order.
    listed: usize,
    requested: Option<Requested>,
    project: SharedString,
    id: SharedString,
    work: Work,
    _subscriptions: Vec<Subscription>,
}

impl Working for ApplicationView {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

impl ApplicationView {
    pub fn new(project: SharedString, id: SharedString, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let application = Query::new(fetch::application(&id), cx);
        let projects = Query::new(fetch::projects(), cx);
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Find a resource"));
        let subscriptions = vec![
            cx.observe(&application, |_, _, cx| cx.notify()),
            cx.observe(&projects, |_, _, cx| cx.notify()),
            cx.subscribe(&search, |_, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            }),
        ];
        Self {
            application,
            projects,
            tab: Tab::Resources,
            manifests: None,
            history: None,
            search,
            listed: resources::AT_ONCE,
            requested: None,
            project,
            id,
            work: Work::default(),
            _subscriptions: subscriptions,
        }
    }

    fn project(&self, cx: &Context<Self>) -> Option<Project> {
        let projects = self.projects.read(cx).value()?;
        projects.iter().find(|p| p.id == self.project.as_ref()).cloned()
    }

    fn repository(&self, application: &Application, cx: &Context<Self>) -> Option<String> {
        let host = source::github_host(cx);
        source::repository_url(&application.source, self.project(cx).as_ref(), &host)
    }

    fn open_tab(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<Self>) {
        self.tab = tab;
        match tab {
            Tab::Manifests if self.manifests.is_none() => {
                let (view, id) = (cx.weak_entity(), self.id.clone());
                self.manifests = Some(cx.new(|cx| ManifestsView::new(view, &id, window, cx)));
            }
            Tab::History if self.history.is_none() => {
                let (view, application) = (cx.weak_entity(), self.application.clone());
                let (projects, id) = (self.projects.clone(), self.id.clone());
                self.history = Some(cx.new(|cx| HistoryView::new(view, application, projects, &id, cx)));
            }
            _ => {}
        }
        cx.notify();
    }

    /// Compares now. `anew` also renders the source again, which is else kept for each commit.
    fn refresh(&mut self, anew: bool, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.id.clone();
        let body = RefreshApplicationRequest { hard: Some(anew) };
        self.act(
            if anew { "render" } else { "refresh" },
            move |api| api.refresh_application(&id, &body),
            |this, application: Application, window, cx| {
                let words = compared(&application);
                this.application.update(cx, |query, cx| query.put(application, cx));
                touch([Family::GitopsRender], cx);
                toast::note(words, window, cx);
            },
            window,
            cx,
        );
    }

    /// What the page is about in one line: Git's commit, where it goes, when it was looked at.
    fn facts(&self, application: &Application, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let url = self.repository(application, cx);
        let pair = |words: SharedString, value: AnyElement| {
            h_flex()
                .min_w_0()
                .gap(theme::XS)
                .child(div().flex_none().child(words))
                .child(value)
                .into_any_element()
        };
        let branch = application.source.revision.clone().or_else(|| {
            let project = self.project(cx).filter(|_| application.source.repo.is_none());
            project.map(|p| p.default_branch)
        });
        let mut facts = vec![pair(
            branch.filter(|b| !b.is_empty()).unwrap_or_else(|| "Git".into()).into(),
            source::revision(application.revision.as_deref(), url.as_deref(), "not read yet", cx),
        )];
        if application.synced_revision != application.revision || application.synced_revision.is_none() {
            let synced = application.synced_revision.as_deref();
            facts.push(pair(
                "Last synced".into(),
                source::revision(synced, url.as_deref(), "never", cx),
            ));
        }
        facts.push(pair("To".into(), cell::text(labels::destination(application))));
        facts.push(pair(
            "Compared".into(),
            match application.reconciled_at {
                Some(at) => cell::ago(at, cx),
                None => cell::dim("not yet", cx),
            },
        ));
        facts.extend(labels::automation(&application.sync_policy).map(|words| {
            div()
                .id("automated")
                .child("Syncs by itself")
                .tooltip(tip(words))
                .into_any_element()
        }));
        facts
    }

    fn actions(&self, application: &Arc<Application>, cx: &mut Context<Self>) -> [AnyElement; 2] {
        let differs = matches!(
            application.sync_status,
            SyncStatus::OutOfSync | SyncStatus::Missing | SyncStatus::Extraneous
        );
        let refresh = button("refresh", "Refresh")
            .tooltip("Compares the cluster with Git now, instead of within a few minutes")
            .loading(self.work.is("refresh"))
            .on_click(cx.listener(|this, _, window, cx| this.refresh(false, window, cx)))
            .off(needs(Role::Member, cx));
        // Where nothing differs, or it is asked for already, there is nothing to do: the button stays,
        // and is quiet.
        let sync = if differs && !self.waits(application, cx) {
            primary("sync", "Sync")
        } else {
            button("sync", "Sync")
        };
        let (view, asked) = (cx.weak_entity(), application.clone());
        let sync = sync
            .on_click(move |_, window, cx| sync::open(view.clone(), asked.clone(), window, cx))
            .off(labels::sync_off(application, cx));
        [refresh, sync]
    }
}

/// What a comparison found, for a message.
fn compared(application: &Application) -> String {
    if let Some(why) = application.conditions.first() {
        return format!("{} was compared, with a warning: {why}", application.name);
    }
    match labels::differing(application) {
        Some(count) => format!("{}: {count} resources differ from Git.", application.name),
        None if application.sync_status == SyncStatus::Synced => {
            format!("{}: the cluster runs what Git says.", application.name)
        }
        None => format!("{} was compared.", application.name),
    }
}

impl Render for ApplicationView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(application) = self.application.read(cx).value().cloned() else {
            let nothing = region(&self.application, Shape::Rows(6), cx, |_, _| div().into_any_element());
            return Page::new("Application").child(nothing);
        };
        let failed = self.application.read(cx).error().map(|error| {
            let words = format!("This is the last answer; refreshing failed: {error}");
            note(Tone::Warn, words, None, cx)
        });
        let conditions =
            (!application.conditions.is_empty()).then(|| note(Tone::Warn, application.conditions.join("\n"), None, cx));
        let operation = self.operation(&application, cx);
        let notes: Vec<AnyElement> = [failed, operation, conditions].into_iter().flatten().collect();
        let view = cx.entity();
        let selected = TABS.iter().position(|(tab, _)| *tab == self.tab).unwrap_or_default();
        let bar = tabs(
            "application-tabs",
            TABS.map(|(tab, name)| {
                let count = (tab == Tab::Resources).then_some(application.resources.len() as i64);
                (name, count)
            }),
            selected,
            move |ix, window, cx| view.update(cx, |this, cx| this.open_tab(TABS[ix].0, window, cx)),
            cx,
        );
        let content = match self.tab {
            Tab::Resources => self.resources(&application, cx),
            Tab::Manifests => vec![div().size_full().children(self.manifests.clone()).into_any_element()],
            Tab::History => vec![div().w_full().children(self.history.clone()).into_any_element()],
            Tab::Settings => self.settings(&application, cx),
        };
        // One of the two is enough to say that nothing is known, or that nothing is there.
        let same = matches!(
            (application.sync_status, application.health_status),
            (SyncStatus::Unknown, HealthStatus::Unknown) | (SyncStatus::Missing, HealthStatus::Missing)
        );
        Page::new(application.name.clone())
            .lead(labels::state(&application))
            .when(!same, |page| {
                page.lead(labels::health(
                    application.health_status,
                    application.health_message.as_deref(),
                ))
            })
            .facts(self.facts(&application, cx))
            .tabs(bar)
            .actions(self.actions(&application, cx))
            .when(self.tab == Tab::Manifests, Page::fill)
            .when(!notes.is_empty(), |page| {
                page.child(
                    gpui_component::v_flex()
                        .w_full()
                        .flex_none()
                        .gap(theme::SM)
                        .children(notes),
                )
            })
            .children(content)
    }
}

/// Where the settings of an application that has nothing yet are changed.
fn look_at_settings(view: &Entity<ApplicationView>) -> AnyElement {
    let view = view.clone();
    button("to-settings", "Look at the settings")
        .icon(icons::settings())
        .on_click(move |_, window, cx| view.update(cx, |this, cx| this.open_tab(Tab::Settings, window, cx)))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_comparison_is_told_in_one_sentence() {
        let mut application = Application {
            name: "web".into(),
            sync_status: SyncStatus::Synced,
            resource_count: 9,
            ..Default::default()
        };
        assert_eq!(compared(&application), "web: the cluster runs what Git says.");
        application.sync_status = SyncStatus::OutOfSync;
        application.out_of_sync_count = 2;
        assert_eq!(compared(&application), "web: 2 of 9 resources differ from Git.");
        application.conditions = vec!["The cluster does not answer.".into()];
        assert!(compared(&application).ends_with("The cluster does not answer."));
    }
}
