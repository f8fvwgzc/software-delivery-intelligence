//! Projects: every connected repository, how its last scan went and what waits for a person.

use gpui::{
    AnyElement, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _, Subscription,
    Window, div,
};
use gpui_component::h_flex;
use gpui_component::input::{InputEvent, InputState};
use sdi_client::models::{Project, ProjectStatus};
use sdi_ui::parts::{
    Col, Frame, Page, Shape, Status, Table, TableRow, button, cell, empty, more_rows, placeholder, primary, region,
    search_box, segmented,
};
use sdi_ui::theme;
use sdi_ui::{ProjectTab, Route, go, icons, words};

use crate::project::{self, Projects};

/// Rows before "Show all".
const SHOWN: usize = 60;

pub struct ProjectsView {
    projects: Projects,
    search: Entity<InputState>,
    /// Only those that wait for somebody.
    waiting: bool,
    all: bool,
    _subscriptions: Vec<Subscription>,
}

impl ProjectsView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let projects = project::all(cx);
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Find a project"));
        let subscriptions = vec![
            cx.observe(&projects, |_, _, cx| cx.notify()),
            cx.subscribe(&search, |_, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            }),
        ];
        Self {
            projects,
            search,
            waiting: false,
            all: false,
            _subscriptions: subscriptions,
        }
    }

    fn table(&self, projects: &[Project], cx: &mut Context<Self>) -> AnyElement {
        const COLS: [Col; 6] = [
            Col::flex("Project", 1.),
            Col::flex("What it is", 2.2),
            Col::fixed("Waits for you", 120.),
            Col::fixed("Mode", 60.),
            Col::fixed("Maturity", 56.).right(),
            Col::fixed("Last scan", 96.).right(),
        ];
        let typed = self.search.read(cx).value();
        let found = found(projects, &typed, self.waiting);
        if found.is_empty() {
            return self.nothing_found(cx);
        }
        let shown = if self.all { found.len() } else { SHOWN };
        let rows: Vec<TableRow> = found
            .iter()
            .take(shown)
            .map(|p| {
                let waits = match project::attention(p) {
                    Some((words, tone)) => Status::new(words, tone).into_any_element(),
                    None => div().into_any_element(),
                };
                let scan = match p.status {
                    ProjectStatus::Ready | ProjectStatus::Failed => match p.last_scanned_at {
                        Some(at) => cell::ago(at, cx),
                        None => cell::dim("Never", cx),
                    },
                    _ => project::scan_status(p).into_any_element(),
                };
                let maturity = match p.last_scanned_at {
                    Some(_) => cell::number(p.maturity_score),
                    None => cell::dim(words::NONE, cx),
                };
                let mode = if project::may_act(p) { "Execute" } else { "Observe" };
                TableRow::new([
                    cell::name(project::name(p)),
                    cell::dim(about(p).to_owned(), cx),
                    waits,
                    cell::dim(mode, cx),
                    maturity,
                    scan,
                ])
                .to(ProjectTab::Understanding.of(p.id.clone()))
            })
            .collect();
        let hidden = found.len().saturating_sub(shown);
        let more = (hidden > 0).then(|| {
            let show = cx.listener(|this, _, _, cx| {
                this.all = true;
                cx.notify();
            });
            more_rows("more-projects", format!("Show {hidden} more"), show, cx)
        });
        div()
            .w_full()
            .child(Table::new("projects", COLS).rows(rows))
            .children(more)
            .into_any_element()
    }

    fn nothing_found(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.search.read(cx).value().trim().is_empty() {
            let text = "Every scan went well and every question has an answer.";
            return empty(icons::ok(), "Nothing waits for you", text, None, cx);
        }
        let clear = button("clear", "Clear the search").on_click(cx.listener(|this, _, window, cx| {
            this.search.update(cx, |input, cx| input.set_value("", window, cx));
            this.waiting = false;
            cx.notify();
        }));
        let text = "The search looks at names, descriptions, languages and technologies.";
        empty(
            icons::search(),
            "No project matches",
            text,
            Some(clear.into_any_element()),
            cx,
        )
    }
}

/// One line on a project: what the scan wrote, else what the repository says of itself.
fn about(project: &Project) -> &str {
    if project.tldr.is_empty() {
        &project.description
    } else {
        &project.tldr
    }
}

/// The projects with every typed word somewhere in them, by name.
fn found<'a>(projects: &'a [Project], typed: &str, waiting: bool) -> Vec<&'a Project> {
    let typed = typed.to_lowercase();
    let mut found: Vec<&Project> = projects
        .iter()
        .filter(|p| !waiting || project::attention(p).is_some())
        .filter(|p| {
            let all = [
                p.repo_full_name.as_str(),
                &p.name,
                &p.description,
                &p.tldr,
                &p.primary_language,
                &p.stack.join(" "),
            ]
            .join(" ")
            .to_lowercase();
            typed.split_whitespace().all(|word| all.contains(word))
        })
        .collect();
    found.sort_by_key(|p| project::name(p).to_lowercase());
    found
}

impl Render for ProjectsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (count, waiting) = self.projects.read(cx).value().map_or((0, 0), |projects| {
            let waiting = projects.iter().filter(|p| project::attention(p).is_some()).count();
            (projects.len(), waiting)
        });
        let connect =
            |id: &'static str| primary(id, "Connect a repository").on_click(|_, _, cx| go(Route::Connect, cx));
        if count == 0 && self.projects.read(cx).value().is_some() {
            let text = "SDI scans it, keeps the facts and asks only what it cannot find out.";
            let title = "No repository is connected yet";
            let action = connect("connect-first").into_any_element();
            let first = empty(icons::projects(), title, text, Some(action), cx);
            return Page::new("Projects").fill().child(placeholder(first));
        }
        let list = region(&self.projects, Shape::Rows(6), cx, |projects, cx| {
            self.table(projects, cx)
        });
        let mut frame = Frame::new("Connected repositories").flush();
        if count > 0 {
            let view = cx.entity();
            let labels = ["All".to_owned(), format!("Waits for you {waiting}")];
            let pick = move |ix: usize, _: &mut Window, cx: &mut gpui::App| {
                view.update(cx, |this, cx| {
                    this.waiting = ix == 1;
                    cx.notify();
                });
            };
            frame = frame.count(count as i64).action(
                h_flex()
                    .gap(theme::SM)
                    .child(segmented("waiting", labels, usize::from(self.waiting), pick))
                    .child(search_box(&self.search, cx)),
            );
        }
        let page = Page::new("Projects").child(frame.child(list));
        if count > 0 {
            page.action(connect("connect"))
        } else {
            page
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(name: &str, stack: &[&str], open_questions: i64) -> Project {
        Project {
            name: name.into(),
            repo_full_name: format!("acme/{name}"),
            stack: stack.iter().map(|s| (*s).to_owned()).collect(),
            open_questions,
            ..Default::default()
        }
    }

    #[test]
    fn every_typed_word_must_be_in_it_and_names_are_in_order() {
        let projects = [
            project("web", &["React"], 2),
            project("api", &["Axum", "Kafka"], 0),
            project("Admin", &["React"], 0),
        ];
        let names = |typed: &str, waiting| -> Vec<&str> {
            found(&projects, typed, waiting)
                .iter()
                .map(|p| p.name.as_str())
                .collect()
        };
        assert_eq!(names("", false), ["Admin", "api", "web"]);
        assert_eq!(names("react", false), ["Admin", "web"]);
        assert_eq!(names("acme kafka", false), ["api"]);
        assert_eq!(names("", true), ["web"]);
        assert!(names("react", true) == ["web"] && names("zzz", false).is_empty());
    }
}
