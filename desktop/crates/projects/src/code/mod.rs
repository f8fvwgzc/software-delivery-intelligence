//! Files: the repository as the last scan saw it. The page stays while another file opens in it and
//! follows the route.

mod file;
mod list;
mod tree;

use std::collections::HashSet;

use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FocusHandle, IntoElement, ParentElement as _, Render,
    ScrollStrategy, SharedString, Styled as _, Subscription, UniformListScrollHandle, Window, div,
};
use gpui_component::input::{InputEvent, InputState};
use sdi_client::models::{Fact, Project, RepoFile};
use sdi_client::{GetRepoFileQuery, ListFactsQuery};
use sdi_ui::parts::{CodeView, Page, Shape, Width, language_of, placeholder, region, skeleton};
use sdi_ui::{Fetch, Query, Route, app, icons, words};

use self::tree::{Tree, folders_over};
use crate::panes::panes;
use crate::project::{self, Projects, Scanned};

pub struct FilesView {
    id: SharedString,
    /// The file or folder that is open; empty for the root.
    path: SharedString,
    projects: Projects,
    tree: Scanned<Tree>,
    facts: Scanned<Vec<Fact>>,
    /// The file at the right, or the README of the folder.
    file: Option<(SharedString, Entity<Query<RepoFile>>, Subscription)>,
    code: Option<Entity<CodeView>>,
    /// Markdown as it was typed, not as it reads.
    source: bool,
    search: Entity<InputState>,
    open: HashSet<SharedString>,
    /// The lines of the tree at the left.
    lines: Vec<usize>,
    /// The line the keyboard is at.
    at: Option<usize>,
    scroll: UniformListScrollHandle,
    focus: FocusHandle,
    subscriptions: Vec<Subscription>,
}

impl FilesView {
    pub fn new(id: SharedString, path: SharedString, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let projects = project::all(cx);
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Find a file"));
        let subscriptions = vec![
            cx.observe_in(&projects, window, |this: &mut Self, _, window, cx| {
                this.follow(window, cx)
            }),
            cx.observe_in(&app(cx), window, |this, state, window, cx| {
                let route = state.read(cx).route.clone();
                match route {
                    Route::Code { project, path } if project == this.id && path != this.path => {
                        this.path = path;
                        this.arrive(window, cx);
                    }
                    _ => {}
                }
            }),
            cx.subscribe(&search, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.relist(cx);
                }
            }),
        ];
        let mut this = Self {
            id,
            path,
            projects,
            tree: Scanned::new("tree", |api, id| api.get_repo_tree(id).map(|tree| Tree::of(&tree))),
            facts: Scanned::new("facts", |api, id| api.list_facts(id, &ListFactsQuery::default())),
            file: None,
            code: None,
            source: false,
            search,
            open: HashSet::new(),
            lines: Vec::new(),
            at: None,
            scroll: UniformListScrollHandle::new(),
            focus: cx.focus_handle(),
            subscriptions,
        };
        this.follow(window, cx);
        this
    }

    fn project(&self, cx: &App) -> Option<Project> {
        project::find(&self.projects, &self.id, cx)
    }

    /// Asks for the tree of the last scan.
    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        let Some(project) = self.project(cx).filter(|p| p.last_scanned_at.is_some()) else {
            return;
        };
        if let Some(tree) = self.tree.follow(&project, cx) {
            let seen = cx.observe_in(&tree, window, |this, _, window, cx| this.arrive(window, cx));
            self.subscriptions.push(seen);
            self.arrive(window, cx);
        }
    }

    /// Opens what the route names: its folders in the tree, and the file at the right.
    fn arrive(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open
            .extend(folders_over(&self.path).map(|folder| SharedString::from(folder.to_owned())));
        if let Some(tree) = self.tree.value(cx) {
            if tree.inside(&self.path).is_some() && !self.path.is_empty() {
                self.open.insert(self.path.clone());
            }
            self.relist(cx);
            let at = self.lines.iter().position(|ix| tree.nodes[*ix].path == self.path);
            if let Some(at) = at {
                self.at = Some(at);
                self.scroll.scroll_to_item(at, ScrollStrategy::Nearest);
            }
            self.read(&tree, window, cx);
        }
        cx.notify();
    }

    /// The file to show for the open path. A path a cut tree does not have is asked for all the same.
    fn wanted(&self, tree: &Tree) -> Option<SharedString> {
        if tree.inside(&self.path).is_some() {
            return tree.readme(&self.path);
        }
        (tree.get(&self.path).is_some() || tree.truncated).then(|| self.path.clone())
    }

    fn read(&mut self, tree: &Tree, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.wanted(tree) else {
            self.file = None;
            return;
        };
        // The commit is part of the key: a file of a commit never changes, so nothing asks twice.
        let key = SharedString::from(format!("file/{}/{}/{path}", self.id, tree.commit));
        if self.file.as_ref().is_some_and(|(of, ..)| *of == key) {
            return;
        }
        let (id, query) = (self.id.clone(), GetRepoFileQuery { path: path.to_string() });
        let file = Query::new(Fetch::new(key.clone(), move |api| api.get_repo_file(&id, &query)), cx);
        let seen = cx.observe_in(&file, window, |this, _, window, cx| this.show(window, cx));
        self.file = Some((key, file, seen));
        self.source = false;
        self.show(window, cx);
    }

    /// Puts the text of the file into the code view.
    fn show(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        let Some(file) = self
            .file
            .as_ref()
            .and_then(|(_, file, _)| file.read(cx).value().cloned())
        else {
            return;
        };
        if !file.fact_ids.is_empty()
            && let Some(project) = self.project(cx)
            && let Some(facts) = self.facts.follow(&project, cx)
        {
            self.subscriptions.push(cx.observe(&facts, |_, _, cx| cx.notify()));
        }
        if file.binary {
            return;
        }
        let (text, language) = (SharedString::from(file.content.clone()), language_of(&file.path));
        match &self.code {
            Some(code) => code.update(cx, |code, cx| code.show(text, language, window, cx)),
            None => self.code = Some(CodeView::new(text, language, window, cx)),
        }
    }

    fn relist(&mut self, cx: &mut Context<Self>) {
        if let Some(tree) = self.tree.value(cx) {
            self.lines = tree.lines(&self.open, &self.search.read(cx).value());
            self.at = self.at.filter(|at| *at < self.lines.len());
        }
        cx.notify();
    }
}

impl Render for FilesView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = Page::new("Files").width(Width::Full).fill();
        let tree = self.tree.query().cloned();
        let content: AnyElement = match (self.project(cx), tree) {
            (Some(project), Some(tree)) => region(&tree, Shape::Rows(12), cx, |tree, cx| {
                panes(self.list(tree, cx), self.right(tree, &project, cx), cx)
            }),
            (Some(_), None) => placeholder(project::unscanned(&self.id, icons::code(), "Files", cx)),
            (None, _) => skeleton(Shape::Rows(12)),
        };
        let page = match (self.project(cx), self.tree.value(cx)) {
            (Some(project), Some(tree)) => {
                page.subtitle(format!("{} at {}", project.default_branch, words::sha(&tree.commit)))
            }
            _ => page,
        };
        page.child(div().size_full().child(content))
    }
}
