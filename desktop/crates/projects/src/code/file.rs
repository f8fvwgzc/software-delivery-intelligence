//! What is open at the right: a file as code, markdown as it reads, or what is in a folder.

use std::sync::Arc;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClipboardItem, Context, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div,
};
use gpui_component::h_flex;
use sdi_client::models::{Fact, Project, RepoFile};
use sdi_ui::parts::{
    Col, Shape, Table, TableRow, Tone, button, cell, empty, icon_button, markdown, note, placeholder, region,
    segmented, skeleton, tip,
};
use sdi_ui::theme::{self, palette};
use sdi_ui::{Route, go, icons, toast, words};

use super::FilesView;
use super::tree::Tree;
use crate::panes::{bar, reading};
use crate::project;

impl FilesView {
    pub(super) fn right(&self, tree: &Arc<Tree>, project: &Project, cx: &mut Context<Self>) -> AnyElement {
        let folder = tree.inside(&self.path);
        let file = self.file.as_ref().map(|(_, file, _)| file.clone());
        let head = bar(cx).child(self.crumbs(project, folder.is_some(), cx));
        let body = gpui_component::v_flex().size_full();
        if let Some(inside) = folder {
            let root = self.path.is_empty();
            let list = (!root || file.is_none()).then(|| self.entries(inside, cx));
            let readme = file.map(|file| {
                region(&file, Shape::Text(8), cx, |file, cx| {
                    markdown(
                        SharedString::from(format!("readme-{}", file.path)),
                        file.content.clone(),
                        cx,
                    )
                })
            });
            let content = div()
                .w_full()
                .flex()
                .flex_col()
                .gap(theme::XXL)
                .children(list)
                .children(readme);
            let key = format!("folder/{}/{}", self.id, self.path);
            return body.child(head).child(reading(key, content, cx)).into_any_element();
        }
        let Some(file) = file else {
            let text = "The last scan saw no file or folder here. Pick one at the left.";
            let nothing = empty(icons::file(), "Nothing at this path", text, None, cx);
            return body.child(head).child(placeholder(nothing)).into_any_element();
        };
        let (value, forbidden) = {
            let read = file.read(cx);
            (read.value().cloned(), read.error().is_some_and(|e| e.is_forbidden()))
        };
        match value {
            Some(value) => body
                .child(
                    head.child(self.file_facts(&value, cx))
                        .children(self.file_actions(&value, cx)),
                )
                .child(self.text(&value, cx)),
            None if forbidden => {
                let text = "This looks like a secret, such as .env, *.pem or id_rsa. SDI never shows what is in \
                            these files, even when the repository has them.";
                let title = "Files that look like secrets are not shown";
                body.child(head)
                    .child(placeholder(empty(icons::lock(), title, text, None, cx)))
            }
            None => {
                let waiting = region(&file, Shape::Text(12), cx, |_, _| skeleton(Shape::Text(12)));
                body.child(head).child(div().w_full().p(theme::XL).child(waiting))
            }
        }
        .into_any_element()
    }

    /// Where the file is, each folder a way to it.
    fn crumbs(&self, project: &Project, folder: bool, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let mut steps = vec![(project::name(project), SharedString::default())];
        for (ix, _) in self.path.match_indices('/').chain([(self.path.len(), "")]) {
            let path = &self.path[..ix];
            if !path.is_empty() {
                let name = path.rsplit('/').next().unwrap_or(path);
                steps.push((name.to_owned().into(), path.to_owned().into()));
            }
        }
        let last = steps.len() - 1;
        let id = self.id.clone();
        h_flex()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .gap(theme::XS)
            .text_size(theme::BODY)
            .text_color(p.dim)
            .children(steps.into_iter().enumerate().map(|(ix, (name, path))| {
                let route = Route::code(id.clone(), path);
                let step = div().id(("step", ix)).min_w_0().truncate().child(name);
                h_flex()
                    .min_w_0()
                    .gap(theme::XS)
                    .when(ix > 0, |s| {
                        s.child(div().flex_none().text_color(p.line_strong).child("/"))
                    })
                    .child(if ix == last {
                        step.text_color(p.ink)
                    } else {
                        step.cursor_pointer()
                            .hover(move |s| s.text_color(p.ink))
                            .on_click(move |_, _, cx| go(route.clone(), cx))
                    })
                    .when(ix == last && !folder, |s| s.flex_shrink_0())
            }))
            .into_any_element()
    }

    /// How long it is, and what the scan read in it: why the file matters.
    fn file_facts(&self, file: &RepoFile, cx: &App) -> AnyElement {
        let mut words = Vec::new();
        // Of a file that is cut only the server knows how long it is, and it says bytes.
        if !file.binary && !file.truncated {
            words.push(words::counted(file.content.lines().count(), "line"));
        }
        words.push(words::bytes(file.size));
        if !file.fact_ids.is_empty() {
            words.push(words::counted(file.fact_ids.len(), "fact"));
        }
        let read = self
            .facts
            .value(cx)
            .and_then(|facts| facts_words(&facts, &file.fact_ids));
        div()
            .id("file-facts")
            .flex_none()
            .text_size(theme::CAPTION)
            .text_color(palette(cx).dim)
            .child(words.join(" · "))
            .when_some(read, |s, read| s.tooltip(tip(format!("The scan read here: {read}"))))
            .into_any_element()
    }

    fn file_actions(&self, file: &RepoFile, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut actions = Vec::new();
        if is_markdown(file) {
            let view = cx.entity();
            let pick = move |ix: usize, _: &mut gpui::Window, cx: &mut App| {
                view.update(cx, |this, cx| {
                    this.source = ix == 1;
                    cx.notify();
                });
            };
            actions.push(segmented(
                "markdown",
                ["Read", "Source"],
                usize::from(self.source),
                pick,
            ));
        }
        let path = file.path.clone();
        let copy = icon_button("copy-path", icons::copy(), "Copy the path").on_click(move |_, window, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(path.clone()));
            toast::ok("The path is copied", window, cx);
        });
        let url = file.html_url.clone();
        let github =
            icon_button("github", icons::external(), "Open on GitHub").on_click(move |_, _, cx| cx.open_url(&url));
        actions.push(h_flex().flex_none().child(copy).child(github).into_any_element());
        actions
    }

    fn text(&self, file: &RepoFile, cx: &mut Context<Self>) -> AnyElement {
        if file.binary {
            let url = file.html_url.clone();
            let open = button("open-github", "Open on GitHub").on_click(move |_, _, cx| cx.open_url(&url));
            let text = "An image, an archive or a program. GitHub can show or download it.";
            let title = "This is not a text file";
            return placeholder(empty(icons::file(), title, text, Some(open.into_any_element()), cx));
        }
        if file.content.is_empty() {
            return placeholder(empty(
                icons::file(),
                "The file is empty",
                "There is nothing in it.",
                None,
                cx,
            ));
        }
        let cut = file.truncated.then(|| {
            let words = format!(
                "This is the first MB of {}. GitHub has the whole file.",
                words::bytes(file.size)
            );
            div().flex_none().p(theme::SM).child(note(Tone::Quiet, words, None, cx))
        });
        let body = if is_markdown(file) && !self.source {
            let text = markdown(
                SharedString::from(format!("text-{}", file.path)),
                file.content.clone(),
                cx,
            );
            reading(format!("file/{}/{}", self.id, file.path), text, cx)
        } else {
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .children(self.code.clone())
                .into_any_element()
        };
        gpui_component::v_flex()
            .flex_1()
            .min_h_0()
            .w_full()
            .children(cut)
            .child(body)
            .into_any_element()
    }

    fn entries(&self, inside: Vec<&super::tree::Node>, cx: &App) -> AnyElement {
        const COLS: [Col; 2] = [Col::flex("Name", 1.), Col::fixed("Size", 80.).right()];
        if inside.is_empty() {
            return empty(
                icons::folder_open(),
                "The folder is empty",
                "The last scan saw nothing in it.",
                None,
                cx,
            );
        }
        let rows = inside.into_iter().map(|node| {
            let (name, size) = if node.is_dir {
                (format!("{}/", node.name), String::new())
            } else {
                (node.name.to_string(), words::bytes(node.size))
            };
            TableRow::new([cell::name(name), cell::dim(size, cx)]).to(Route::code(self.id.clone(), node.path.clone()))
        });
        Table::new("entries", COLS).rows(rows).into_any_element()
    }
}

fn is_markdown(file: &RepoFile) -> bool {
    let name = file.path.to_lowercase();
    !file.binary && (file.language == "markdown" || name.ends_with(".md") || name.ends_with(".markdown"))
}

/// `React 19.1, Vite 7`, for the facts with these ids; those that are not known are counted.
fn facts_words(facts: &[Fact], ids: &[String]) -> Option<String> {
    let known: Vec<String> = facts
        .iter()
        .filter(|fact| ids.contains(&fact.id))
        .map(|fact| format!("{} {}", fact.label, fact.value).trim().to_owned())
        .collect();
    let others = ids.len().saturating_sub(known.len());
    match (known.is_empty(), others) {
        (true, 0) => None,
        (true, n) => Some(words::counted(n, "fact")),
        (false, 0) => Some(known.join(", ")),
        (false, n) => Some(format!("{} and {n} more", known.join(", "))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn facts_are_named_and_the_others_counted() {
        let fact = |id: &str, label: &str, value: &str| Fact {
            id: id.into(),
            label: label.into(),
            value: value.into(),
            ..Default::default()
        };
        let facts = [fact("f1", "React", "19.1"), fact("f2", "Vite", "")];
        let words = |ids: &[&str]| facts_words(&facts, &ids.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>());
        assert_eq!(words(&["f1", "f2"]).as_deref(), Some("React 19.1, Vite"));
        assert_eq!(words(&["f1", "x"]).as_deref(), Some("React 19.1 and 1 more"));
        assert_eq!(words(&["x", "y"]).as_deref(), Some("2 facts"));
        assert_eq!(words(&[]), None);
    }

    #[test]
    fn markdown_is_known_by_name() {
        let file = |path: &str, binary| RepoFile {
            path: path.into(),
            binary,
            ..Default::default()
        };
        assert!(is_markdown(&file("docs/README.MD", false)));
        assert!(!is_markdown(&file("a.md", true)) && !is_markdown(&file("a.rs", false)));
    }
}
