//! Documents written from the facts of the last scan: the list at the left, the open one at the right.

use std::path::{Path, PathBuf};

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AppContext as _, ClipboardItem, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
};
use gpui_component::{h_flex, v_flex};
use sdi_client::ListDocumentsQuery;
use sdi_client::models::{Document, DocumentKind, GenerateDocumentRequest, Role};
use sdi_ui::parts::{
    Off as _, Page, Pick, Shape, Width, empty, icon_button, markdown, menu_button, more_rows, placeholder, primary,
    region, scroll_memory, skeleton,
};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{Family, Fetch, Query, Work, Working, icons, needs, toast, touch, words};

use crate::panes::{bar, panes, reading};
use crate::project::{self, Projects};

/// How many are asked for at first, and at most.
const SHOWN: i64 = 50;
const MOST: i64 = 200;
const GENERATE: &str = "generate";

const KINDS: [DocumentKind; 8] = [
    DocumentKind::Readme,
    DocumentKind::Architecture,
    DocumentKind::DeploymentGuide,
    DocumentKind::Runbook,
    DocumentKind::Adr,
    DocumentKind::UatPlan,
    DocumentKind::ExecutiveReport,
    DocumentKind::EngineeringReport,
];

pub struct DocumentsView {
    id: SharedString,
    projects: Projects,
    documents: Entity<Query<Vec<Document>>>,
    limit: i64,
    /// The one that was picked; the newest until then.
    picked: Option<SharedString>,
    open: Option<(SharedString, Entity<Query<Document>>, Subscription)>,
    /// The kind that is being written.
    writing: Option<DocumentKind>,
    work: Work,
    _subscriptions: Vec<Subscription>,
}

impl Working for DocumentsView {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

impl DocumentsView {
    pub fn new(id: SharedString, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let projects = project::all(cx);
        let documents = Query::new(list(&id, SHOWN), cx);
        let subscriptions = vec![
            cx.observe(&projects, |_: &mut Self, _, cx| cx.notify()),
            cx.observe(&documents, |this, _, cx| this.follow(cx)),
        ];
        let mut this = Self {
            id,
            projects,
            documents,
            limit: SHOWN,
            picked: None,
            open: None,
            writing: None,
            work: Work::default(),
            _subscriptions: subscriptions,
        };
        this.follow(cx);
        this
    }

    /// Asks for the text of the document that is open: the list has none.
    fn follow(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let documents = self.documents.read(cx).value().cloned().unwrap_or_default();
        let Some(id) = shown(&documents, self.picked.as_deref()) else {
            self.open = None;
            return;
        };
        if self.open.as_ref().is_some_and(|(of, ..)| *of == id) {
            return;
        }
        let of = id.clone();
        let query = Query::new(
            Fetch::new(format!("document/{id}"), move |api| api.get_document(&of)),
            cx,
        );
        let seen = cx.observe(&query, |_, _, cx| cx.notify());
        self.open = Some((id, query, seen));
    }

    fn pick(&mut self, id: SharedString, cx: &mut Context<Self>) {
        self.picked = Some(id);
        self.follow(cx);
    }

    fn generate(&mut self, kind: DocumentKind, window: &mut Window, cx: &mut Context<Self>) {
        self.writing = Some(kind);
        let (id, body) = (self.id.clone(), GenerateDocumentRequest { kind });
        self.act(
            GENERATE,
            move |api| api.generate_document(&id, &body),
            |this, document: Document, window, cx| {
                toast::ok(format!("{} is written", kind_label(document.kind)), window, cx);
                this.picked = Some(document.id.into());
                touch([Family::Documents], cx);
            },
            window,
            cx,
        );
    }

    fn generate_menu(&self, id: &'static str, scanned: bool, cx: &mut Context<Self>) -> AnyElement {
        let off = needs(Role::Member, cx)
            .or_else(|| (!scanned).then(|| "Documents are written from the first scan on".into()));
        let busy = self.work.is(GENERATE);
        let label = match self.writing.filter(|_| busy) {
            Some(kind) => format!("Writing: {}", kind_label(kind)),
            None => "Write a document".into(),
        };
        let button = primary(id, label).loading(busy);
        if off.is_some() {
            return button.off(off);
        }
        let picks = KINDS.map(|kind| {
            let view = cx.entity();
            Pick::new(kind_label(kind), move |window, cx| {
                view.update(cx, |this, cx| this.generate(kind, window, cx));
            })
        });
        menu_button(button.dropdown_caret(true), picks.into())
    }

    fn list(&self, documents: &[Document], cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let open = self.open.as_ref().map(|(id, ..)| id.clone());
        let rows: Vec<AnyElement> = newest_first(documents)
            .into_iter()
            .map(|document| {
                let id = SharedString::from(document.id.clone());
                let on = open.as_ref() == Some(&id);
                v_flex()
                    .id(SharedString::from(format!("document-{id}")))
                    .w_full()
                    .flex_none()
                    .px(theme::SM)
                    .py(dp(6.))
                    .rounded(theme::RADIUS_ROW)
                    .cursor_pointer()
                    .map(|s| {
                        if on {
                            s.bg(p.selected)
                        } else {
                            s.hover(move |s| s.bg(p.hover))
                        }
                    })
                    .child(div().w_full().truncate().child(kind_label(document.kind)))
                    .child(
                        div()
                            .w_full()
                            .truncate()
                            .text_size(theme::CAPTION)
                            .text_color(p.dim)
                            .child(words::ago(document.generated_at)),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.pick(id.clone(), cx)))
                    .into_any_element()
            })
            .collect();
        // The server says no total: a full answer may have older ones behind it.
        let more = (documents.len() as i64 >= self.limit && self.limit < MOST).then(|| {
            let show = cx.listener(|this, _, _, cx| {
                this.limit = MOST;
                let fetch = list(&this.id, MOST);
                this.documents.update(cx, |documents, cx| documents.ask(fetch, cx));
            });
            more_rows("older", "Show older ones", show, cx)
        });
        let scroll = scroll_memory(SharedString::from(format!("documents/{}", self.id)), cx);
        v_flex()
            .id("documents")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&scroll)
            .p(dp(6.))
            .gap(dp(1.))
            .children(rows)
            .children(more)
            .into_any_element()
    }

    fn reader(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some((id, query, _)) = &self.open else {
            return div().into_any_element();
        };
        let (key, query) = (format!("document/{id}"), query.clone());
        region(&query, Shape::Text(12), cx, |document, cx| {
            let dim = palette(cx).dim;
            let made = format!(
                "Written {} from {} at {}",
                words::when(document.generated_at),
                words::counted(document.facts_used, "fact"),
                words::sha(&document.commit_sha)
            );
            let text = document.markdown.clone();
            let copy = icon_button("copy", icons::copy(), "Copy as markdown").on_click(move |_, window, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                toast::ok("The document is copied", window, cx);
            });
            let file = document.clone();
            let save = icon_button("save", icons::download(), "Save as a file")
                .on_click(cx.listener(move |_, _, window, cx| save(&file, window, cx)));
            // The text starts with its title, so the line over it says only where it is from.
            let made = div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(theme::CAPTION)
                .text_color(dim)
                .child(made);
            let head = bar(cx).child(made).child(h_flex().flex_none().child(copy).child(save));
            let body = markdown(SharedString::from(key.clone()), document.markdown.clone(), cx);
            v_flex()
                .size_full()
                .child(head)
                .child(reading(key, body, cx))
                .into_any_element()
        })
    }
}

/// Asks where to, writes the file, and says how it went.
fn save(document: &Document, window: &mut Window, cx: &mut Context<DocumentsView>) {
    let folder = std::env::home_dir().unwrap_or_else(|| PathBuf::from("/"));
    let folder = Some(folder.join("Downloads")).filter(|p| p.is_dir()).unwrap_or(folder);
    let asked = cx.prompt_for_new_path(&folder, Some(&file_name(document)));
    let text = document.markdown.clone();
    cx.spawn_in(window, async move |_, cx| {
        // No path means that the person closed the dialog.
        let Ok(Ok(Some(path))) = asked.await else { return };
        let to = path.clone();
        let written = cx.background_spawn(async move { std::fs::write(to, text) }).await;
        // The window may be closed by now; then nobody is there to be told.
        let _ = cx.update(|window, cx| match written {
            Ok(()) => toast::ok(format!("Saved as {}", name_of(&path)), window, cx),
            Err(error) => toast::note(format!("{} was not saved. {error}", name_of(&path)), window, cx),
        });
    })
    .detach();
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

fn list(id: &SharedString, limit: i64) -> Fetch<Vec<Document>> {
    let of = id.clone();
    let query = ListDocumentsQuery {
        limit: Some(limit),
        ..Default::default()
    };
    Fetch::new(format!("documents/{id}/{limit}"), move |api| {
        api.list_documents(&of, &query)
    })
    .on([Family::Documents])
}

fn newest_first(documents: &[Document]) -> Vec<&Document> {
    let mut documents: Vec<&Document> = documents.iter().collect();
    documents.sort_by_key(|d| std::cmp::Reverse(d.generated_at));
    documents
}

/// The document that is read: the picked one while it exists, else the newest.
fn shown(documents: &[Document], picked: Option<&str>) -> Option<SharedString> {
    let newest = newest_first(documents);
    let picked = newest.iter().find(|d| Some(d.id.as_str()) == picked);
    picked.or(newest.first()).map(|d| d.id.clone().into())
}

fn title(document: &Document) -> SharedString {
    if document.title.is_empty() {
        kind_label(document.kind).into()
    } else {
        document.title.clone().into()
    }
}

/// A name for the file that any system takes.
fn file_name(document: &Document) -> String {
    let title = title(document).to_lowercase();
    let words: Vec<&str> = title
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    match words.is_empty() {
        true => "document.md".into(),
        false => format!("{}.md", words.join("-")),
    }
}

fn kind_label(kind: DocumentKind) -> &'static str {
    match kind {
        DocumentKind::Readme => "README",
        DocumentKind::Architecture => "Architecture",
        DocumentKind::DeploymentGuide => "Deployment guide",
        DocumentKind::Runbook => "Runbook",
        DocumentKind::Adr => "Decision record",
        DocumentKind::UatPlan => "Acceptance test plan",
        DocumentKind::ExecutiveReport => "Executive report",
        DocumentKind::EngineeringReport => "Engineering report",
        _ => "Document",
    }
}

impl Render for DocumentsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = Page::new("Documents").width(Width::Full).fill();
        let Some(project) = project::find(&self.projects, &self.id, cx) else {
            return page.child(skeleton(Shape::Rows(10)));
        };
        let scanned = project.last_scanned_at.is_some();
        let documents = self.documents.read(cx).value().cloned();
        if documents.as_ref().is_some_and(|d| d.is_empty()) {
            let nothing = if scanned {
                let text = "A README, a runbook or a report, written only from what the last scan found out.";
                let write = self.generate_menu("write-first", true, cx);
                empty(icons::documents(), "No document is written yet", text, Some(write), cx)
            } else {
                project::unscanned(&self.id, icons::documents(), "Documents", cx)
            };
            return page.child(placeholder(nothing));
        }
        let query = self.documents.clone();
        let content = region(&query, Shape::Rows(10), cx, |documents, cx| {
            let (list, reader) = (self.list(documents, cx), self.reader(cx));
            panes(list, reader, cx)
        });
        page.action(self.generate_menu("write", scanned, cx))
            .child(div().size_full().child(content))
    }
}

#[cfg(test)]
mod tests {
    use chrono::{TimeDelta, Utc};

    use super::*;

    fn document(id: &str, minutes_ago: i64) -> Document {
        Document {
            id: id.into(),
            generated_at: Utc::now() - TimeDelta::minutes(minutes_ago),
            ..Default::default()
        }
    }

    #[test]
    fn the_newest_is_read_until_another_is_picked() {
        let documents = [document("d1", 50), document("d2", 5), document("d3", 90)];
        assert_eq!(shown(&documents, None).as_deref(), Some("d2"));
        assert_eq!(shown(&documents, Some("d3")).as_deref(), Some("d3"));
        assert_eq!(shown(&documents, Some("deleted")).as_deref(), Some("d2"));
        assert_eq!(shown(&[], Some("d1")), None);
    }

    #[test]
    fn a_file_name_has_only_words() {
        let mut document = document("d1", 0);
        document.title = "Runbook: acme/web (v2)".into();
        assert_eq!(file_name(&document), "runbook-acme-web-v2.md");
        document.title = "…".into();
        assert_eq!(file_name(&document), "document.md");
        document.title.clear();
        document.kind = DocumentKind::UatPlan;
        assert_eq!(file_name(&document), "acceptance-test-plan.md");
    }
}
