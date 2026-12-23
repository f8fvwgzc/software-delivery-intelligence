//! The overview of a project: what it is, what SDI still has to be told about it, how its scan goes,
//! what was read from it, and what SDI may do with it.

mod facts;
mod maturity;
mod questions;
mod scan;
mod settings;
mod summary;

use std::collections::{HashMap, HashSet};

use gpui::{
    AnyElement, App, Context, Entity, IntoElement, ParentElement as _, Render, SharedString, Styled as _, Subscription,
    Window, div,
};
use sdi_client::models::{
    Fact, Pattern, Project, ProjectConfig, ProjectStatus, Question, Scan, SimilarProject, Understanding,
};
use sdi_client::{ListFactsQuery, ListPatternsQuery, ListQuestionsQuery, ListSimilarProjectsQuery};
use sdi_ui::parts::{Off as _, Page, Shape, button, cell, empty, open_url, placeholder, region, skeleton, tabs};
use sdi_ui::{Family, Fetch, Query, Route, Work, Working, go, icons, toast, touch, words};

use self::questions::QuestionForm;
use crate::project::{self, Projects, Scanned};

/// Similar projects that are named.
const SIMILAR: i64 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Summary,
    Facts,
    Maturity,
    Settings,
}

impl Tab {
    /// What there is to see: nothing is known of a project before its first scan.
    fn of(scanned: bool) -> &'static [Tab] {
        if scanned {
            &[Tab::Summary, Tab::Facts, Tab::Maturity, Tab::Settings]
        } else {
            &[Tab::Summary, Tab::Settings]
        }
    }

    fn label(self) -> &'static str {
        match self {
            Tab::Summary => "Summary",
            Tab::Facts => "Facts",
            Tab::Maturity => "Maturity",
            Tab::Settings => "Settings",
        }
    }
}

pub struct OverviewView {
    id: SharedString,
    projects: Projects,
    tab: Tab,
    /// The latest scan, while it is under way or after it failed.
    scan: Option<Entity<Query<Scan>>>,
    /// Whether the steps of the scan are shown; by itself they are when nothing else is.
    steps: Option<bool>,
    questions: Entity<Query<Vec<Question>>>,
    forms: HashMap<String, Entity<QuestionForm>>,
    /// The question that is being answered; the first one until another is picked.
    asked: Option<String>,
    understanding: Scanned<Understanding>,
    similar: Scanned<Vec<SimilarProject>>,
    facts: Scanned<Vec<Fact>>,
    config: Scanned<ProjectConfig>,
    patterns: Option<Entity<Query<Vec<Pattern>>>>,
    /// Sections and maturity axes that are open, by key.
    open: HashSet<String>,
    work: Work,
    subscriptions: Vec<Subscription>,
}

impl Working for OverviewView {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

impl OverviewView {
    pub fn new(id: SharedString, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let projects = project::all(cx);
        let of = id.clone();
        let questions = Query::new(
            Fetch::new(format!("questions/{id}"), move |api| {
                api.list_questions(&of, &ListQuestionsQuery::default())
            })
            .on([Family::Projects]),
            cx,
        );
        let subscriptions = vec![
            cx.observe(&projects, |this: &mut Self, _, cx| this.follow(cx)),
            cx.observe_in(&questions, window, |this, _, window, cx| this.ask(window, cx)),
        ];
        let mut this = Self {
            id,
            projects,
            tab: Tab::Summary,
            scan: None,
            steps: None,
            questions,
            forms: HashMap::new(),
            asked: None,
            understanding: Scanned::new("understanding", |api, id| api.get_understanding(id)),
            similar: Scanned::new("similar", |api, id| {
                api.list_similar_projects(id, &ListSimilarProjectsQuery { limit: Some(SIMILAR) })
            }),
            facts: Scanned::new("facts", |api, id| api.list_facts(id, &ListFactsQuery::default())),
            config: Scanned::new("config", |api, id| api.get_config(id)),
            patterns: None,
            open: HashSet::new(),
            work: Work::default(),
            subscriptions,
        };
        this.follow(cx);
        this.ask(window, cx);
        this
    }

    fn project(&self, cx: &App) -> Option<Project> {
        project::find(&self.projects, &self.id, cx)
    }

    /// Asks for what the open tab shows of the project as it is now.
    fn follow(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let Some(project) = self.project(cx) else { return };
        self.follow_scan(&project, cx);
        if project.last_scanned_at.is_none() {
            return;
        }
        fn watch<T: 'static>(this: &mut OverviewView, query: Option<Entity<Query<T>>>, cx: &mut Context<OverviewView>) {
            if let Some(query) = query {
                this.subscriptions.push(cx.observe(&query, |_, _, cx| cx.notify()));
            }
        }
        match self.tab {
            Tab::Summary => {
                let query = self.understanding.follow(&project, cx);
                watch(self, query, cx);
                let query = self.similar.follow(&project, cx);
                watch(self, query, cx);
            }
            Tab::Facts => {
                let query = self.facts.follow(&project, cx);
                watch(self, query, cx);
            }
            Tab::Maturity => {
                let query = self.understanding.follow(&project, cx);
                watch(self, query, cx);
                if self.patterns.is_none() {
                    let query = Query::new(
                        Fetch::new("patterns", |api| api.list_patterns(&ListPatternsQuery::default())),
                        cx,
                    );
                    self.patterns = Some(query.clone());
                    watch(self, Some(query), cx);
                }
            }
            Tab::Settings => {
                let query = self.config.follow(&project, cx);
                watch(self, query, cx);
            }
        }
    }

    /// The workspace's stream tells of each step of a scan, so the scan is asked for again with it:
    /// it needs no stream of its own.
    fn follow_scan(&mut self, project: &Project, cx: &mut Context<Self>) {
        let wanted = project.status != ProjectStatus::Ready;
        let Some(id) = project.last_scan_id.clone().filter(|_| wanted) else {
            self.scan = None;
            return;
        };
        let call = id.clone();
        let fetch = Fetch::new(format!("scan/{id}"), move |api| api.get_scan(&call)).on([Family::Scans]);
        match &self.scan {
            Some(scan) => scan.update(cx, |scan, cx| scan.ask(fetch, cx)),
            None => {
                let scan = Query::new(fetch, cx);
                self.subscriptions.push(cx.observe(&scan, |_, _, cx| cx.notify()));
                self.scan = Some(scan);
            }
        }
    }

    fn show(&mut self, tab: Tab, cx: &mut Context<Self>) {
        self.tab = tab;
        self.follow(cx);
    }

    fn toggle(&mut self, key: &str, cx: &mut Context<Self>) {
        if !self.open.remove(key) {
            self.open.insert(key.to_owned());
        }
        cx.notify();
    }

    fn start_scan(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.id.clone();
        self.act(
            "scan",
            move |api| api.start_scan(&id),
            |_, _, window, cx| {
                toast::ok("The scan starts in a moment", window, cx);
                touch([Family::Projects, Family::Scans], cx);
            },
            window,
            cx,
        );
    }

    fn scan_button(&self, id: &'static str, project: &Project, cx: &mut Context<Self>) -> AnyElement {
        button(id, "Scan again")
            .icon(icons::refresh())
            .loading(self.work.is("scan"))
            .on_click(cx.listener(|this, _, window, cx| this.start_scan(window, cx)))
            .off(project::scan_off(project, cx))
    }

    /// Where it is and how old what is known of it is.
    fn head_facts(&self, project: &Project, cx: &App) -> Vec<AnyElement> {
        let words = |text: String| div().child(text).into_any_element();
        let mut facts = vec![open_url(project.repo_url.clone(), project.repo_full_name.clone(), cx)];
        facts.push(words(project.default_branch.clone()));
        if !project.is_private {
            facts.push(words("Public".into()));
        }
        if let Some(at) = project.last_scanned_at {
            let scanned = gpui_component::h_flex()
                .gap(sdi_ui::theme::XS)
                .child("Scanned")
                .child(cell::ago(at, cx));
            facts.push(scanned.into_any_element());
        }
        let mode = if project::may_act(project) {
            "Execute mode"
        } else {
            "Observe mode"
        };
        facts.push(words(mode.into()));
        facts
    }

    fn content(&self, project: &Project, window: &Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let scanned = project.last_scanned_at.is_some();
        match self.tab {
            Tab::Settings => return self.settings(project, cx),
            Tab::Facts if scanned => return self.facts_tab(project, cx),
            Tab::Maturity if scanned => return self.maturity_tab(cx),
            _ => {}
        }
        let mut content: Vec<AnyElement> = self.scan_region(project, cx).into_iter().collect();
        if scanned {
            content.push(self.summary(project, window, cx));
        }
        content
    }
}

impl Render for OverviewView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = Page::new("Overview");
        let Some(project) = self.project(cx) else {
            if self.projects.read(cx).value().is_none() {
                let projects = self.projects.clone();
                return page.child(region(&projects, Shape::Rows(8), cx, |_, _| skeleton(Shape::Rows(8))));
            }
            let all = button("all", "All projects").on_click(|_, _, cx| go(Route::Projects, cx));
            let text = "It was deleted, or it belongs to another workspace.";
            let title = "This project is not here";
            let gone = empty(icons::projects(), title, text, Some(all.into_any_element()), cx);
            return page.fill().child(placeholder(gone));
        };
        let shown = Tab::of(project.last_scanned_at.is_some());
        let selected = shown.iter().position(|tab| *tab == self.tab).unwrap_or(0);
        let view = cx.entity();
        let pick = move |ix: usize, _: &mut Window, cx: &mut App| view.update(cx, |this, cx| this.show(shown[ix], cx));
        let labels = shown.iter().map(|tab| (tab.label(), None));
        let mut page = page
            .heading(project::name(&project))
            .facts(self.head_facts(&project, cx))
            .tabs(tabs("overview", labels, selected, pick, cx))
            .action(self.scan_button("scan", &project, cx));
        if project.status != ProjectStatus::Ready {
            page = page.lead(project::scan_status(&project));
        }
        page.children(self.content(&project, window, cx))
    }
}

/// `4 of 12`, for what is counted while it grows.
fn of_all(n: i64, all: i64) -> String {
    format!("{} of {}", words::number(n), words::number(all))
}
