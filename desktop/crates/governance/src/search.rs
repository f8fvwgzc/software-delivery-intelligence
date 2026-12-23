//! Search over everything SDI knows: code, documents, pipelines, patterns, decisions, conversations.
//! One box; each result says where it is from and leads there.

use std::ops::Range;
use std::time::Duration;

use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, HighlightStyle, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _, StyledText,
    Subscription, Task, Window, div, relative,
};
use gpui_component::input::{InputEvent, InputState};
use gpui_component::{h_flex, v_flex};
use sdi_client::SearchKnowledgeQuery;
use sdi_client::models::{KnowledgeHit, KnowledgeKind, Project};
use sdi_ui::parts::{Page, Pick, Width, dropdown, empty, placeholder, region_of, text_input};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{Family, Fetch, ProjectTab, Query, Route, app, go, go_instead, icons};

use crate::{decisions, patterns, projects};

/// Fewer letters than this find everything and nothing.
const SHORTEST: usize = 2;
const LIMIT: i64 = 25;
/// How long somebody has to pause before their words are looked for.
const PAUSE: Duration = Duration::from_millis(250);
/// Letters of a result that are shown.
const EXCERPT: usize = 260;

/// What a result can be, and what we call it.
const KINDS: [(KnowledgeKind, &str); 8] = [
    (KnowledgeKind::Code, "Code"),
    (KnowledgeKind::Iac, "Infrastructure"),
    (KnowledgeKind::CiCd, "CI and CD"),
    (KnowledgeKind::Document, "Documents"),
    (KnowledgeKind::Architecture, "Architecture"),
    (KnowledgeKind::Pattern, "Patterns"),
    (KnowledgeKind::Decision, "Decisions"),
    (KnowledgeKind::Conversation, "Conversations"),
];

fn kind(kind: KnowledgeKind) -> SharedString {
    KINDS
        .iter()
        .find(|(known, _)| *known == kind)
        .map_or_else(|| kind.label().into(), |(_, label)| (*label).into())
}

/// Where a result comes from.
#[derive(Debug, Clone, PartialEq)]
enum Place {
    Page(Route),
    Pattern(String),
    Decision(String),
}

fn place(hit: &KnowledgeHit) -> Option<Place> {
    let (project, about) = (hit.project_id.clone(), hit.ref_id.clone());
    let tab = |tab| (!project.is_empty()).then(|| Place::Page(Route::project(project.clone(), tab)));
    match hit.kind {
        KnowledgeKind::Pattern => (!about.is_empty()).then_some(Place::Pattern(about)),
        KnowledgeKind::Decision => (!about.is_empty()).then_some(Place::Decision(about)),
        KnowledgeKind::Conversation => (!about.is_empty()).then(|| Place::Page(Route::proposal(about))),
        // A generated document has an id; one that was found in the repository is a file of it.
        KnowledgeKind::Document if !about.is_empty() || hit.path.is_empty() => tab(ProjectTab::Documents),
        KnowledgeKind::Architecture => tab(ProjectTab::Architecture),
        _ if project.is_empty() => None,
        _ if hit.path.is_empty() => tab(ProjectTab::Understanding),
        _ => Some(Place::Page(Route::code(project, hit.path.clone()))),
    }
}

/// The words that are marked in a result.
fn terms(typed: &str) -> Vec<String> {
    typed
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|word| word.chars().count() >= SHORTEST)
        .map(str::to_ascii_lowercase)
        .collect()
}

/// Where the words are in a text, in order and without overlap.
fn marks(text: &str, terms: &[String]) -> Vec<Range<usize>> {
    // Lowering ASCII only keeps every place where it is.
    let lower = text.to_ascii_lowercase();
    let mut found: Vec<Range<usize>> = terms
        .iter()
        .flat_map(|term| lower.match_indices(term.as_str()).map(|(at, word)| at..at + word.len()))
        .collect();
    found.sort_by_key(|range| (range.start, std::cmp::Reverse(range.end)));
    let mut end = 0;
    found.retain(|range| {
        let free = range.start >= end;
        if free {
            end = range.end;
        }
        free
    });
    found
}

/// One paragraph of the snippet that starts shortly before the first of the words.
fn excerpt(snippet: &str, terms: &[String]) -> String {
    let text = snippet.split_whitespace().collect::<Vec<_>>().join(" ");
    let first = marks(&text, terms).first().map_or(0, |range| range.start);
    // A little of what stands before it, from the start of a word on.
    let words = text[..first]
        .char_indices()
        .filter(|(_, c)| *c == ' ')
        .map(|(at, _)| at + 1);
    let start = match text[..first].chars().count() {
        0..=60 => 0,
        _ => words.rev().nth(5).unwrap_or(first),
    };
    let rest = &text[start..];
    let mut shown: String = rest.chars().take(EXCERPT).collect();
    if start > 0 {
        shown.insert(0, '…');
    }
    if rest.chars().count() > EXCERPT {
        shown.push('…');
    }
    shown
}

fn marked(text: impl Into<SharedString>, terms: &[String], cx: &App) -> StyledText {
    let text: SharedString = text.into();
    let style = HighlightStyle {
        color: Some(palette(cx).ink),
        font_weight: Some(FontWeight::SEMIBOLD),
        ..Default::default()
    };
    let marks: Vec<_> = marks(&text, terms).into_iter().map(|range| (range, style)).collect();
    StyledText::new(text).with_highlights(marks)
}

pub struct SearchView {
    /// What is looked for: the words of the route.
    query: SharedString,
    input: Entity<InputState>,
    project: Option<String>,
    kind: Option<KnowledgeKind>,
    projects: Entity<Query<Vec<Project>>>,
    hits: Option<Entity<Query<Vec<KnowledgeHit>>>>,
    /// Waits for the pause in typing.
    pause: Option<Task<()>>,
    _subscriptions: [Subscription; 3],
}

impl SearchView {
    pub fn new(query: SharedString, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Search code, documents, decisions and conversations")
                .default_value(query.clone())
        });
        input.update(cx, |input, cx| input.focus(window, cx));
        let projects = Query::new(projects(), cx);
        let subscriptions = [
            cx.subscribe(&input, |this: &mut Self, _, event: &InputEvent, cx| match event {
                InputEvent::Change => this.typed(cx),
                InputEvent::PressEnter { .. } => this.look(cx),
                _ => {}
            }),
            cx.observe(&projects, |_, _, cx| cx.notify()),
            // Back, forward and the search of the window change the words while the page stays.
            cx.observe_in(&app(cx), window, |this, state, window, cx| {
                if let Route::Search { query } = state.read(cx).route.clone()
                    && query != this.query
                {
                    this.query = query.clone();
                    if this.input.read(cx).value() != query {
                        this.input.update(cx, |input, cx| input.set_value(query, window, cx));
                    }
                    this.ask(cx);
                }
            }),
        ];
        let mut this = Self {
            query,
            input,
            project: None,
            kind: None,
            projects,
            hits: None,
            pause: None,
            _subscriptions: subscriptions,
        };
        this.ask(cx);
        this
    }

    fn typed(&mut self, cx: &mut Context<Self>) {
        self.pause = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PAUSE).await;
            this.update(cx, |this, cx| this.look(cx)).ok();
        }));
    }

    /// Takes over what was typed. It is part of the address, so back leads out of the search and
    /// not through every letter.
    fn look(&mut self, cx: &mut Context<Self>) {
        let typed: SharedString = self.input.read(cx).value().trim().to_owned().into();
        self.pause = None;
        if typed == self.query {
            return;
        }
        self.query = typed.clone();
        self.ask(cx);
        go_instead(Route::Search { query: typed }, cx);
    }

    fn is_long_enough(&self) -> bool {
        self.query.trim().chars().count() >= SHORTEST
    }

    fn ask(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        if !self.is_long_enough() {
            return;
        }
        let body = SearchKnowledgeQuery {
            q: self.query.trim().to_owned(),
            project_id: self.project.clone(),
            kinds: self.kind.map(|kind| kind.as_str().to_owned()),
            limit: Some(LIMIT),
        };
        let key = format!(
            "search/{}/{}/{}",
            self.project.as_deref().unwrap_or_default(),
            self.kind.map(KnowledgeKind::as_str).unwrap_or_default(),
            body.q
        );
        let fetch = Fetch::new(key, move |api| api.search_knowledge(&body)).on([Family::Scans]);
        match &self.hits {
            Some(hits) => hits.update(cx, |query, cx| query.ask(fetch, cx)),
            None => {
                let hits = Query::new(fetch, cx);
                cx.observe(&hits, |_, _, cx| cx.notify()).detach();
                self.hits = Some(hits);
            }
        }
    }

    fn hit(&self, ix: usize, hit: &KnowledgeHit, terms: &[String], cx: &App) -> AnyElement {
        let p = palette(cx);
        let title = if hit.title.is_empty() { &hit.path } else { &hit.title };
        let mut from = vec![kind(hit.kind)];
        if !hit.project_name.is_empty() {
            from.push(hit.project_name.clone().into());
        }
        if !hit.path.is_empty() && hit.path != *title {
            from.push(hit.path.clone().into());
        }
        let row = v_flex()
            .id(("hit", ix))
            .w_full()
            .px(theme::SM)
            .py(dp(10.))
            .gap(dp(3.))
            .border_t_1()
            .border_color(p.hairline)
            .child(
                h_flex()
                    .w_full()
                    .min_w_0()
                    .gap(theme::MD)
                    .child(div().flex_1().min_w_0().truncate().text_size(theme::BODY).child(marked(
                        title.clone(),
                        terms,
                        cx,
                    )))
                    .child(
                        div()
                            .flex_none()
                            .max_w(relative(0.55))
                            .truncate()
                            .text_size(theme::CAPTION)
                            .text_color(p.dim)
                            .child(from.join(" · ")),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .line_clamp(2)
                    .text_ellipsis()
                    .text_size(theme::CAPTION)
                    .line_height(relative(1.5))
                    .text_color(p.dim)
                    .child(marked(excerpt(&hit.snippet, terms), terms, cx)),
            );
        match place(hit) {
            None => row.into_any_element(),
            Some(place) => row
                .cursor_pointer()
                .hover(move |s| s.bg(p.hover))
                .on_click(move |_, window, cx| match place.clone() {
                    Place::Page(route) => go(route, cx),
                    Place::Pattern(id) => patterns::open(&id, None, window, cx),
                    Place::Decision(id) => decisions::open(&id, window, cx),
                })
                .into_any_element(),
        }
    }

    fn results(&self, cx: &mut Context<Self>) -> AnyElement {
        let hits = match &self.hits {
            Some(hits) if self.is_long_enough() => hits.clone(),
            _ => {
                return placeholder(empty(
                    icons::search(),
                    "What are you looking for?",
                    "Use your own words. SDI looks for the meaning too.",
                    None,
                    cx,
                ));
            }
        };
        let words = self.query.clone();
        let narrowed = self.project.is_some() || self.kind.is_some();
        region_of(
            &hits,
            6,
            |cx| {
                let text = if narrowed {
                    "Try it in all projects and in everything."
                } else {
                    "Only what a scan has read can be found."
                };
                placeholder(empty(
                    icons::search(),
                    format!("Nothing about “{words}”"),
                    text,
                    None,
                    cx,
                ))
            },
            cx,
            |hits, cx| {
                let terms = terms(&self.query);
                let rows: Vec<AnyElement> = hits
                    .iter()
                    .enumerate()
                    .map(|(ix, hit)| self.hit(ix, hit, &terms, cx))
                    .collect();
                v_flex().w_full().children(rows).into_any_element()
            },
        )
    }

    /// Which projects, and which kinds of things.
    fn filters(&self, cx: &Context<Self>) -> [AnyElement; 2] {
        let view = cx.entity();
        let all = self.projects.read(cx).value().cloned();
        let all = all.as_ref().map_or(&[][..], |all| all.as_slice());
        let in_project = |label: String, project: Option<String>| {
            let (view, chosen) = (view.clone(), self.project == project);
            Pick::new(label, move |_, cx| {
                let project = project.clone();
                view.update(cx, |this, cx| {
                    this.project = project;
                    this.ask(cx);
                });
            })
            .chosen(chosen)
        };
        let mut places = vec![in_project("All projects".into(), None)];
        places.extend(all.iter().map(|p| in_project(p.name.clone(), Some(p.id.clone()))));
        let project = all.iter().find(|p| Some(&p.id) == self.project.as_ref());
        let project = project.map_or_else(|| "All projects".to_owned(), |p| p.name.clone());

        let of_kind = |label: &'static str, one: Option<KnowledgeKind>| {
            let view = view.clone();
            Pick::new(label, move |_, cx| {
                view.update(cx, |this, cx| {
                    this.kind = one;
                    this.ask(cx);
                });
            })
            .chosen(self.kind == one)
        };
        let mut kinds = vec![of_kind("Everything", None)];
        kinds.extend(KINDS.iter().map(|(one, label)| of_kind(label, Some(*one))));
        [
            dropdown("search-project", project, places),
            dropdown("search-kind", self.kind.map_or("Everything".into(), kind), kinds),
        ]
    }
}

impl Render for SearchView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let input = text_input(&self.input)
            .cleanable(true)
            .prefix(icons::search().size(theme::ICON).text_color(p.dim));
        Page::new("Search").width(Width::Reading).child(
            v_flex()
                .w_full()
                .gap(theme::LG)
                .child(
                    h_flex()
                        .w_full()
                        .px(theme::SM)
                        .gap(theme::SM)
                        .child(div().flex_1().min_w_0().child(input))
                        .children(self.filters(cx)),
                )
                .child(self.results(cx)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(kind: KnowledgeKind, project: &str, path: &str, about: &str) -> KnowledgeHit {
        KnowledgeHit {
            kind,
            project_id: project.into(),
            path: path.into(),
            ref_id: about.into(),
            ..Default::default()
        }
    }

    #[test]
    fn a_result_leads_to_where_it_comes_from() {
        let code = hit(KnowledgeKind::Code, "p1", "src/db.ts", "");
        assert_eq!(place(&code), Some(Place::Page(Route::code("p1", "src/db.ts"))));
        let talk = hit(KnowledgeKind::Conversation, "p1", "", "pr1");
        assert_eq!(place(&talk), Some(Place::Page(Route::proposal("pr1"))));
        let pattern = hit(KnowledgeKind::Pattern, "", "", "fly-io");
        assert_eq!(place(&pattern), Some(Place::Pattern("fly-io".into())));
        let readme = hit(KnowledgeKind::Document, "p1", "README.md", "");
        assert_eq!(place(&readme), Some(Place::Page(Route::code("p1", "README.md"))));
        assert_eq!(place(&hit(KnowledgeKind::Code, "", "src/db.ts", "")), None);
    }

    #[test]
    fn words_are_marked_once_whatever_their_case() {
        let terms = terms("Pool a pooling, db_url");
        assert_eq!(terms, ["pool", "pooling", "db_url"]);
        let text = "Größe: POOLING of DB_URL pool";
        let marked: Vec<&str> = marks(text, &terms).into_iter().map(|range| &text[range]).collect();
        assert_eq!(marked, ["POOLING", "DB_URL", "pool"]);
    }

    #[test]
    fn an_excerpt_starts_near_the_first_word() {
        let long = format!("{} connection pool\n  size", "é ".repeat(80));
        let shown = excerpt(&long, &terms("pool"));
        assert!(
            shown.starts_with('…') && shown.ends_with("connection pool size"),
            "{shown}"
        );
        assert_eq!(excerpt("a  b", &[]), "a b");
        assert!(excerpt(&"x".repeat(400), &[]).ends_with('…'));
    }
}
