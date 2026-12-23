//! What a project declares in its manifests, the packages with known problems first.

mod packages;

use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
};
use gpui_component::h_flex;
use gpui_component::input::{InputEvent, InputState};
use sdi_client::SecurityOverviewQuery;
use sdi_client::models::{DependabotStatus, DependenciesResponse, Project, SecurityOverview, Vulnerability};
use sdi_ui::parts::{
    Col, Frame, Page, Pick, Shape, Status, Table, TableRow, Tone, cell, dropdown, empty, link, more_rows, note,
    placeholder, region, search_box, segmented, skeleton, tip,
};
use sdi_ui::theme::{self, palette};
use sdi_ui::{Family, Fetch, ProjectTab, Query, Route, icons, words};

use self::packages::{Wanted, elsewhere, fixed_in, found};
use crate::project::{self, Projects, Scanned};

/// Rows before "Show more".
const SHOWN: usize = 50;

pub struct DependenciesView {
    id: SharedString,
    projects: Projects,
    declared: Scanned<DependenciesResponse>,
    /// Known problems. They are read from GitHub or OSV, so the list does not wait for them.
    security: Entity<Query<SecurityOverview>>,
    search: Entity<InputState>,
    /// The one ecosystem that is shown; `None` for all.
    ecosystem: Option<SharedString>,
    only_vulnerable: bool,
    all: bool,
    subscriptions: Vec<Subscription>,
}

impl DependenciesView {
    pub fn new(id: SharedString, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let projects = project::all(cx);
        let of = id.clone();
        let security = Query::new(
            Fetch::new(format!("security/{id}"), move |api| {
                api.security_overview(&of, &SecurityOverviewQuery::default())
            })
            .on([Family::Security])
            .about(id.clone()),
            cx,
        );
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Find a package or manifest"));
        let subscriptions = vec![
            cx.observe(&projects, |this: &mut Self, _, cx| this.follow(cx)),
            cx.observe(&security, |_, _, cx| cx.notify()),
            cx.subscribe(&search, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.all = false;
                    cx.notify();
                }
            }),
        ];
        let mut this = Self {
            id,
            projects,
            declared: Scanned::new("dependencies", |api, id| api.list_dependencies(id)),
            security,
            search,
            ecosystem: None,
            only_vulnerable: false,
            all: false,
            subscriptions,
        };
        this.follow(cx);
        this
    }

    fn follow(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let project = project::find(&self.projects, &self.id, cx).filter(|p| p.last_scanned_at.is_some());
        if let Some(query) = project.and_then(|project| self.declared.follow(&project, cx)) {
            self.subscriptions.push(cx.observe(&query, |_, _, cx| cx.notify()));
        }
    }

    fn table(&self, declared: &DependenciesResponse, cx: &mut Context<Self>) -> AnyElement {
        const COLS: [Col; 5] = [
            Col::flex("Package", 1.5),
            Col::flex("Version", 0.8),
            Col::flex("Known problem", 1.4),
            Col::fixed("Used in", 80.),
            Col::flex("Manifest", 1.2),
        ];
        if declared.dependencies.is_empty() {
            let text = "The scan found no manifest that names packages, such as package.json or Cargo.toml.";
            return empty(icons::dependencies(), "Nothing is declared", text, None, cx);
        }
        let security = self.security.read(cx).value().cloned();
        let problems = security.as_ref().map_or(&[][..], |s| &s.vulnerabilities);
        let wanted = Wanted {
            typed: &self.search.read(cx).value(),
            ecosystem: self.ecosystem.as_deref(),
            only_vulnerable: self.only_vulnerable,
        };
        let found = found(&declared.dependencies, problems, &wanted);
        if found.is_empty() {
            let (title, text) = if self.only_vulnerable && problems.is_empty() {
                (
                    "No known problem",
                    "No advisory is about a version that is declared here.",
                )
            } else {
                (
                    "No package matches",
                    "The search looks at the names of packages and their manifests.",
                )
            };
            return empty(icons::search(), title, text, None, cx);
        }
        let hidden = if self.all { 0 } else { found.len().saturating_sub(SHOWN) };
        let shown = found.len() - hidden;
        let rows = found
            .into_iter()
            .take(shown)
            .enumerate()
            .map(|(ix, (package, problems))| {
                TableRow::new([
                    cell::name(package.name.clone()),
                    cell::mono(words::or_none(&package.version), cx),
                    problem_cell(ix, &problems, cx),
                    cell::dim(scope_label(&package.scope).to_owned(), cx),
                    cell::dim(package.manifest_path.clone(), cx),
                ])
                .to(Route::code(self.id.clone(), package.manifest_path.clone()))
            });
        let table = Table::new("dependencies", COLS).rows(rows);
        let more = (hidden > 0).then(|| {
            let show = cx.listener(|this, _, _, cx| {
                this.all = true;
                cx.notify();
            });
            more_rows("more-packages", format!("Show {hidden} more"), show, cx)
        });
        div().w_full().child(table).children(more).into_any_element()
    }

    fn filters(&self, declared: &DependenciesResponse, cx: &mut Context<Self>) -> AnyElement {
        let view = cx.entity();
        let show = move |only: usize, _: &mut Window, cx: &mut App| {
            view.update(cx, |this, cx| {
                (this.only_vulnerable, this.all) = (only == 1, false);
                cx.notify();
            });
        };
        let pick = |label: String, value: Option<SharedString>| {
            let (view, chosen) = (cx.entity(), self.ecosystem == value);
            Pick::new(label, move |_, cx| {
                view.update(cx, |this, cx| {
                    (this.ecosystem, this.all) = (value.clone(), false);
                    cx.notify();
                });
            })
            .chosen(chosen)
        };
        let ecosystems = (declared.by_ecosystem.len() > 1).then(|| {
            let all = pick("All ecosystems".into(), None);
            let each = declared.by_ecosystem.iter().map(|e| {
                let label = format!("{} ({})", ecosystem_label(&e.ecosystem), words::number(e.count));
                pick(label, Some(e.ecosystem.clone().into()))
            });
            let current = self.ecosystem.as_deref().map_or("All ecosystems", ecosystem_label);
            dropdown("ecosystem", current.to_owned(), [all].into_iter().chain(each).collect())
        });
        let count = self.security.read(cx).value().map(|security| {
            let only = Wanted {
                typed: "",
                ecosystem: None,
                only_vulnerable: true,
            };
            found(&declared.dependencies, &security.vulnerabilities, &only).len()
        });
        let labels = [
            "All".to_owned(),
            count.map_or("Vulnerable".into(), |n| format!("Vulnerable {n}")),
        ];
        let vulnerable = segmented("vulnerable", labels, usize::from(self.only_vulnerable), show);
        h_flex()
            .gap(theme::SM)
            .child(vulnerable)
            .children(ecosystems)
            .child(search_box(&self.search, cx))
            .into_any_element()
    }

    /// Whether Dependabot keeps the packages up to date, and where that is set up.
    fn dependabot(&self, status: Option<&DependabotStatus>, cx: &App) -> Vec<AnyElement> {
        let words = |text: String| div().child(text).into_any_element();
        let to = |words: &'static str| link(ProjectTab::Security.of(self.id.clone()), words, cx);
        let Some(status) = status.filter(|status| status.configured) else {
            return vec![words("Dependabot is not set up".into()), to("Set it up")];
        };
        let of = status.ecosystems.iter().map(|e| ecosystem_label(e)).collect::<Vec<_>>();
        let mut facts = vec![words(if of.is_empty() {
            "Dependabot is on".into()
        } else {
            format!("Dependabot updates {}", of.join(", "))
        })];
        if status.open_pull_requests > 0 {
            facts.push(link(
                ProjectTab::PullRequests.of(self.id.clone()),
                words::counted(status.open_pull_requests, "open pull request"),
                cx,
            ));
        }
        if !status.config_path.is_empty() {
            let path = status.config_path.clone();
            facts.push(link(Route::code(self.id.clone(), path.clone()), path, cx));
        }
        facts
    }

    /// Problems the table cannot show: they are in packages that the declared ones bring along.
    fn elsewhere(&self, declared: &DependenciesResponse, cx: &App) -> Option<AnyElement> {
        let security = self.security.read(cx).value()?;
        let others = elsewhere(&declared.dependencies, &security.vulnerabilities);
        let words = format!("{} in indirect packages", words::counted(others, "known problem"));
        (others > 0).then(|| link(ProjectTab::Security.of(self.id.clone()), words, cx))
    }

    /// Why no problem is marked, when they could not be read.
    fn unread(&self, cx: &App) -> Option<AnyElement> {
        let security = self.security.read(cx);
        let error = security.error().filter(|_| security.value().is_none())?;
        let words = format!("Known problems could not be read, so none are marked here. {error}");
        Some(note(Tone::Warn, words, None, cx))
    }
}

/// The worst problem of a package and the version without it; every problem in the tooltip.
fn problem_cell(ix: usize, problems: &[&Vulnerability], cx: &App) -> AnyElement {
    let Some(worst) = problems.first() else {
        return div().into_any_element();
    };
    let all = problems
        .iter()
        .map(|p| p.summary.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let (word, tone) = severity(&worst.severity);
    let fix = match fixed_in(problems) {
        Some(version) => format!("Fixed in {version}"),
        None => "No fix yet".into(),
    };
    h_flex()
        .id(("problem", ix))
        .w_full()
        .min_w_0()
        .gap(theme::SM)
        .child(Status::new(word, tone))
        .child(div().min_w_0().truncate().text_color(palette(cx).dim).child(fix))
        .tooltip(tip(all))
        .into_any_element()
}

/// Only what needs somebody soon has a colour.
fn severity(word: &str) -> (&'static str, Tone) {
    match word {
        "critical" => ("Critical", Tone::Bad),
        "high" => ("High", Tone::Bad),
        "medium" => ("Medium", Tone::Warn),
        "low" => ("Low", Tone::Quiet),
        _ => ("Unrated", Tone::Quiet),
    }
}

fn ecosystem_label(key: &str) -> &str {
    match key {
        "yarn" => "Yarn",
        "cargo" => "Cargo",
        "poetry" => "Poetry",
        "go" | "gomod" => "Go modules",
        "maven" => "Maven",
        "gradle" => "Gradle",
        "composer" => "Composer",
        "bundler" => "Bundler",
        "mix" => "Mix",
        "nuget" => "NuGet",
        "docker" => "Docker",
        "github_actions" | "github-actions" => "GitHub Actions",
        "terraform" => "Terraform",
        "helm" => "Helm",
        other => other,
    }
}

fn scope_label(key: &str) -> &str {
    match key {
        "runtime" => "Runtime",
        "dev" => "Dev",
        "build" => "Build",
        other => other,
    }
}

impl DependenciesView {
    /// Before the first scan there is nothing to list.
    fn unscanned(&self, project: Option<&Project>, cx: &App) -> AnyElement {
        if project.is_none() && self.projects.read(cx).value().is_none() {
            return skeleton(Shape::Rows(10));
        }
        placeholder(project::unscanned(&self.id, icons::dependencies(), "Dependencies", cx))
    }
}

impl Render for DependenciesView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = Page::new("Dependencies");
        let Some(query) = self.declared.query().cloned() else {
            let project = project::find(&self.projects, &self.id, cx);
            return page.fill().child(self.unscanned(project.as_ref(), cx));
        };
        let list = region(&query, Shape::Rows(10), cx, |declared, cx| self.table(declared, cx));
        let frame = Frame::new("Declared packages").flush();
        let Some(declared) = self.declared.value(cx) else {
            return page.child(frame.child(list));
        };
        if declared.dependencies.is_empty() {
            return page.fill().child(placeholder(list));
        }
        let frame = frame
            .count(declared.dependencies.len() as i64)
            .action(self.filters(&declared, cx));
        let mut facts = self.dependabot(declared.dependabot.as_ref(), cx);
        facts.extend(self.elsewhere(&declared, cx));
        page.facts(facts).children(self.unread(cx)).child(frame.child(list))
    }
}
