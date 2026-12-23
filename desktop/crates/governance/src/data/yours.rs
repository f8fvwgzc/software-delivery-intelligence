//! Taking the workspace's data along, emptying the code cache, and deleting everything.

use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Local, Utc};
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Subscription, Window, div,
};
use gpui_component::button::ButtonVariants as _;
use gpui_component::input::{InputEvent, InputState};
use gpui_component::{h_flex, v_flex};
use sdi_client::models::{DataExport, Role, Workspace};
use sdi_ui::parts::{
    Confirm, Field, Frame, Off as _, Status, Tone, button, close_dialog, confirm, danger, dialog_body, ghost, note,
    open_dialog, text_input,
};
use sdi_ui::theme::{self, dp};
use sdi_ui::{Work, Working, app, needs, toast, words};

use super::{DataView, Saved};
use crate::rows::{Setting, foot};
use crate::workspace;

/// `acme-2026-12-23.json`.
fn file_name(slug: &str, at: DateTime<Utc>) -> String {
    let safe: String = slug
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' { c } else { '-' })
        .collect();
    format!("{safe}-{}.json", at.with_timezone(&Local).format("%Y-%m-%d"))
}

/// The parts that did not answer, as the export says so itself.
fn missing(export: &DataExport) -> Vec<String> {
    export
        .errors
        .iter()
        .map(|(service, why)| format!("{service}: {why}"))
        .collect()
}

/// Where downloads usually go.
fn downloads() -> PathBuf {
    let home = std::env::home_dir().unwrap_or_default();
    let folder = home.join("Downloads");
    if folder.is_dir() { folder } else { home }
}

/// The path as people write it.
fn short(path: &Path) -> String {
    std::env::home_dir()
        .and_then(|home| path.strip_prefix(home).ok().map(|rest| format!("~/{}", rest.display())))
        .unwrap_or_else(|| path.display().to_string())
}

impl DataView {
    pub(super) fn yours(&self, cx: &mut Context<Self>) -> AnyElement {
        let export = button("export", "Export…")
            .loading(self.work.is("export"))
            .on_click(cx.listener(|this, _, window, cx| this.export(window, cx)))
            .off(needs(Role::Admin, cx));
        let purge = button("purge", "Empty")
            .loading(self.work.is("purge"))
            .on_click(cx.listener(|_, _, window, cx| {
                let view = cx.entity();
                confirm(
                    Confirm::new(
                        "Empty the code cache?",
                        "Kept files and file lists are deleted. They are read from GitHub again when somebody opens them.",
                        "Empty",
                    ),
                    move |window, cx| view.update(cx, |this, cx| this.purge(window, cx)),
                    window,
                    cx,
                );
            }))
            .off(needs(Role::Admin, cx));
        let state = app(cx);
        let delete = {
            let current = state.read(cx).workspace().cloned();
            // The loud button is in the dialog: this one only opens it.
            button("delete-workspace", "Delete…")
                .on_click(move |_, window, cx| {
                    if let Some(current) = current.clone() {
                        let title = format!("Delete {}?", current.name);
                        let view = cx.new(|cx| Delete::new(current, window, cx));
                        open_dialog(title, dp(440.), view, window, cx);
                    }
                })
                .off(needs(Role::Owner, cx))
        };
        Frame::new("All of it")
            .flush()
            .child(
                Setting::new("Take it along")
                    .text("Everything SDI stores about this workspace, as one JSON file. Of secrets only the names.")
                    .control(export)
                    .below(self.saved.as_ref().map(|saved| self.saved(saved, cx))),
            )
            .child(
                Setting::new("Empty the code cache")
                    .text("Deletes the kept files and file lists of every project.")
                    .control(purge),
            )
            .child(
                Setting::new("Delete the workspace")
                    .text("Deletes everything SDI stores about it, for everybody. GitHub is not touched.")
                    .control(delete),
            )
            .into_any_element()
    }

    fn saved(&self, saved: &Saved, cx: &App) -> AnyElement {
        let path = saved.path.clone();
        let line = h_flex()
            .pt(theme::XS)
            .gap(theme::SM)
            .child(Status::new(
                format!("Saved as {}, {}", short(&saved.path), words::bytes(saved.bytes as i64)),
                if saved.missing.is_empty() {
                    Tone::Good
                } else {
                    Tone::Warn
                },
            ))
            .child(ghost("show-export", "Show in Finder").on_click(move |_, _, cx| cx.reveal_path(&path)));
        let missing =
            (!saved.missing.is_empty()).then(|| foot(format!("Not complete. {}", saved.missing.join(". ")), cx));
        v_flex().gap(dp(2.)).child(line).children(missing).into_any_element()
    }

    /// Asks where to, then reads and writes in the background: an export can be large.
    fn export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let slug = app(cx)
            .read(cx)
            .workspace()
            .map_or_else(String::new, |w| w.slug.clone());
        let chosen = cx.prompt_for_new_path(&downloads(), Some(&file_name(&slug, Utc::now())));
        cx.spawn_in(window, async move |this, cx| {
            let answer = chosen.await;
            this.update_in(cx, |this, window, cx| match answer {
                Ok(Ok(Some(path))) => this.save(path, window, cx),
                Ok(Err(error)) => toast::note(format!("No file could be chosen: {error}"), window, cx),
                // Cancelled.
                Ok(Ok(None)) | Err(_) => {}
            })
            .ok();
        })
        .detach();
    }

    fn save(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let id = workspace(cx);
        self.saved = None;
        cx.notify();
        self.act(
            "export",
            move |api| {
                let export = api.export_data(&id)?;
                Ok(write(&export, path))
            },
            |this, written, window, cx| match written {
                Ok(saved) => this.saved = Some(saved),
                Err(why) => toast::note(format!("The file could not be written: {why}"), window, cx),
            },
            window,
            cx,
        );
    }

    fn purge(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = workspace(cx);
        self.act(
            "purge",
            move |api| api.purge_code_cache(&id),
            |_, purged, window, cx| {
                let files = words::counted(purged.files_deleted, "file");
                let lists = words::counted(purged.trees_deleted, "file list");
                toast::ok(format!("{files} and {lists} deleted"), window, cx);
            },
            window,
            cx,
        );
    }
}

fn write(export: &DataExport, path: PathBuf) -> std::io::Result<Saved> {
    let text = serde_json::to_vec_pretty(export)?;
    fs::write(&path, &text)?;
    Ok(Saved {
        path,
        bytes: text.len() as u64,
        missing: missing(export),
    })
}

/// Deleting a workspace takes its name, typed.
struct Delete {
    workspace: Workspace,
    typed: Entity<InputState>,
    error: Option<SharedString>,
    work: Work,
    _typed: Subscription,
}

impl Working for Delete {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

/// Whether what was typed is the name. Letters count as they are written.
fn is_name(typed: &str, name: &str) -> bool {
    !name.is_empty() && typed.trim() == name
}

impl Delete {
    fn new(workspace: Workspace, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let typed = cx.new(|cx| InputState::new(window, cx).placeholder(workspace.name.clone()));
        typed.update(cx, |typed, cx| typed.focus(window, cx));
        let changed = cx.subscribe(&typed, |this: &mut Self, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.error = None;
                cx.notify();
            }
        });
        Self {
            workspace,
            typed,
            error: None,
            work: Work::default(),
            _typed: changed,
        }
    }

    fn delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !is_name(&self.typed.read(cx).value(), &self.workspace.name) {
            return;
        }
        let id = self.workspace.id.clone();
        self.act_or(
            "delete",
            move |api| api.delete_workspace(&id),
            |_, _, window, cx| {
                close_dialog(window, cx);
                // Nothing here has anything to show any more.
                app(cx).update(cx, |state, cx| state.sign_out(cx));
            },
            |this, error, _, _| this.error = Some(error.to_string().into()),
            window,
            cx,
        );
    }
}

impl Render for Delete {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let name = &self.workspace.name;
        let why = (!is_name(&self.typed.read(cx).value(), name)).then(|| format!("Type {name} first").into());
        let projects = words::counted(self.workspace.project_count, "project");
        let content = v_flex()
            .gap(theme::LG)
            .child(div().child(format!(
                "{projects} with everything SDI knows about them, proposals, decisions, documents, executions, \
                 secrets and the audit trail are deleted on the server, for everybody. Nothing on GitHub changes. \
                 This cannot be undone, and you are signed out.",
            )))
            .child(Field::new(format!("Type {name} to go on"), text_input(&self.typed)))
            .children(
                self.error
                    .as_ref()
                    .map(|error| note(Tone::Bad, error.clone(), None, cx)),
            );
        dialog_body(
            content,
            [
                button("delete-cancel", "Cancel")
                    .ghost()
                    .on_click(|_, window, cx| close_dialog(window, cx))
                    .into_any_element(),
                danger("delete-now", "Delete everything")
                    .loading(self.work.is("delete"))
                    .on_click(cx.listener(|this, _, window, cx| this.delete(window, cx)))
                    .off(why),
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_name_has_nothing_a_folder_would_trip_over() {
        let at = "2026-12-23T12:00:00Z".parse().unwrap();
        assert_eq!(file_name("acme", at), "acme-2026-12-23.json");
        assert_eq!(file_name("a/b c", at), "a-b-c-2026-12-23.json");
    }

    #[test]
    fn only_the_exact_name_deletes() {
        assert!(is_name(" Acme ", "Acme"));
        assert!(!is_name("acme", "Acme") && !is_name("", "") && !is_name("Acme Corp", "Acme"));
    }

    #[test]
    fn an_export_says_what_it_lacks() {
        let mut export = DataExport::default();
        assert!(missing(&export).is_empty());
        export.errors.insert("execution".into(), "did not answer".into());
        assert_eq!(missing(&export), ["execution: did not answer"]);
    }

    #[test]
    fn an_export_is_written_whole() {
        let path = std::env::temp_dir().join(format!("sdi-export-{}.json", std::process::id()));
        let saved = write(&DataExport::default(), path.clone()).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        fs::remove_file(&path).unwrap();
        assert_eq!(saved.bytes, text.len() as u64);
        assert_eq!(
            serde_json::from_str::<DataExport>(&text).unwrap(),
            DataExport::default()
        );
    }
}
