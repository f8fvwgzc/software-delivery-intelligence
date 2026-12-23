//! The files an option would add: a list, each file in a sheet, all of them into a folder.

use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use gpui::{
    AnyElement, AppContext as _, ClipboardItem, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Subscription, Window, div, relative,
};
use gpui_component::{h_flex, v_flex};
use sdi_client::models::{Artifact, Proposal, ProposalOption};
use sdi_ui::parts::{
    CodeView, Frame, ListRow, Shape, Status, Tag, Tone, button, ghost, language_of, open_sheet, region,
};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{Fetch, Query, toast, words};

use super::option::{Tab, quiet};
use super::{ProposalView, focus};

/// The files of the option that is open. They belong to a revision and never change in it.
pub struct Files {
    key: SharedString,
    query: Entity<Query<Vec<Artifact>>>,
    _subscription: Subscription,
}

/// Where a file goes below `root`; `None` for a path that would leave it.
fn place(root: &Path, path: &str) -> Option<PathBuf> {
    let path = Path::new(path);
    let inside = path.components().all(|part| matches!(part, Component::Normal(_)));
    (inside && path.file_name().is_some()).then(|| root.join(path))
}

/// Writes the files below `root`, all or an error that names the file.
fn write(root: &Path, files: &[Artifact]) -> Result<(), String> {
    for file in files {
        let to = place(root, &file.path).ok_or_else(|| format!("{} is no path inside of a repository", file.path))?;
        let folder = to.parent().unwrap_or(root);
        std::fs::create_dir_all(folder)
            .and_then(|()| std::fs::write(&to, &file.content))
            .map_err(|e| format!("{} was not written: {e}", to.display()))?;
    }
    Ok(())
}

/// A name for the folder: `azure-container-apps-files`.
fn folder_name(option: &str) -> String {
    let words = option.split(|c: char| !c.is_ascii_alphanumeric());
    let words: Vec<String> = words.filter(|w| !w.is_empty()).map(str::to_ascii_lowercase).collect();
    format!("{}-files", words.join("-")).trim_start_matches('-').to_owned()
}

impl ProposalView {
    /// Asks for the files that are to be shown now. They can be large: not before somebody wants them.
    pub(super) fn follow_files(&mut self, cx: &mut Context<Self>) {
        let Some(proposal) = self.proposal.read(cx).value().cloned() else {
            return;
        };
        let Some(option) = focus(&proposal, self.chosen.as_deref()) else {
            return;
        };
        if self.tab != Tab::Files || option.artifact_count == 0 {
            return;
        }
        let (id, option_id) = (proposal.id.clone(), option.id.clone());
        // The files of a new proposal are written after its options: their number is part of the key.
        let key = SharedString::from(format!(
            "proposal/{id}/files/{option_id}/{}/{}",
            proposal.revision, option.artifact_count
        ));
        if self.files.as_ref().is_some_and(|files| files.key == key) {
            return;
        }
        let fetch = Fetch::new(key.clone(), move |api| api.list_option_artifacts(&id, &option_id));
        let query = Query::new(fetch, cx);
        let subscription = cx.observe(&query, |_, _, cx| cx.notify());
        self.files = Some(Files {
            key,
            query,
            _subscription: subscription,
        });
    }

    pub(super) fn files(&self, proposal: &Proposal, option: &ProposalOption, cx: &mut Context<Self>) -> AnyElement {
        if self.writing.is_some() && option.artifact_count == 0 {
            let status = Status::new("The files are being written", Tone::Accent).busy(true);
            return Frame::new("").child(status).into_any_element();
        }
        if option.artifact_count == 0 {
            return quiet(
                "This option adds no file to the repository; its plan only runs actions.",
                cx,
            );
        }
        let Some(files) = &self.files else {
            return quiet("The files are not here yet.", cx);
        };
        let title = option.title.clone();
        let may_open = proposal.accepted_option_id.is_none();
        region(&files.query, Shape::Rows(4), cx, |files, cx| {
            let all = files.clone();
            let save = ghost("save", "Save to a folder…").on_click(cx.listener(move |_, _, window, cx| {
                save(all.clone(), &title, window, cx);
            }));
            let rows = files.iter().enumerate().map(|(ix, file)| {
                let shown = file.clone();
                let mut row = ListRow::new(("file", ix), file.path.clone())
                    .first(ix == 0)
                    .detail(file.purpose.clone())
                    .trail(words::counted(file.content.lines().count() as i64, "line"))
                    .on_click(move |_, window, cx| {
                        let view = cx.new(|cx| FileSheet::new(shown.clone(), window, cx));
                        open_sheet(shown.path.clone(), dp(680.), view, window, cx);
                    });
                if file.replaces_existing {
                    row = row.trail(
                        Tag::new("Replaces")
                            .tone(Tone::Warn)
                            .tip("The repository has a file at this path already"),
                    );
                }
                row
            });
            let words = if may_open {
                "Complete and ready to commit. Accept the option with a pull request to do so."
            } else {
                "Complete and ready to commit."
            };
            Frame::new("")
                .flush()
                .child(ListRow::list(rows))
                .foot(
                    h_flex()
                        .w_full()
                        .gap(theme::MD)
                        .child(div().flex_1().min_w_0().child(words))
                        .child(save),
                )
                .into_any_element()
        })
    }
}

/// Asks for a new folder and writes the files there.
fn save(files: Arc<Vec<Artifact>>, option: &str, window: &mut Window, cx: &mut Context<ProposalView>) {
    let home = std::env::home_dir().unwrap_or_default();
    let asked = cx.prompt_for_new_path(&home, Some(&folder_name(option)));
    cx.spawn_in(window, async move |this, cx| {
        // Nothing was chosen, or there is nobody to ask.
        let Ok(Ok(Some(folder))) = asked.await else { return };
        let written = {
            let folder = folder.clone();
            cx.background_spawn(async move { write(&folder, &files) }).await
        };
        this.update_in(cx, |_, window, cx| match written {
            Ok(()) => {
                toast::ok("The files are saved.", window, cx);
                cx.reveal_path(&folder);
            }
            Err(error) => toast::note(error, window, cx),
        })
        .ok();
    })
    .detach();
}

/// A file as a whole.
struct FileSheet {
    file: Artifact,
    code: Entity<CodeView>,
}

impl FileSheet {
    fn new(file: Artifact, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let code = CodeView::new(file.content.clone(), language_of(&file.path), window, cx);
        Self { file, code }
    }
}

impl Render for FileSheet {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let content = self.file.content.clone();
        let copy = button("copy", "Copy").on_click(move |_, window, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(content.clone()));
            toast::ok("Copied", window, cx);
        });
        let about = if self.file.replaces_existing {
            format!("{} It replaces the file that is there.", self.file.purpose.trim_end())
        } else {
            self.file.purpose.clone()
        };
        v_flex()
            .size_full()
            .gap(theme::MD)
            .text_size(theme::BODY)
            .child(
                h_flex()
                    .flex_none()
                    .w_full()
                    .items_start()
                    .gap(theme::LG)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .line_height(relative(1.5))
                            .text_color(p.dim)
                            .child(about),
                    )
                    .child(copy),
            )
            .child(div().flex_1().min_h_0().w_full().child(self.code.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_stays_inside_the_folder() {
        let root = Path::new("/tmp/files");
        assert_eq!(
            place(root, ".github/workflows/deploy.yml"),
            Some(PathBuf::from("/tmp/files/.github/workflows/deploy.yml"))
        );
        for path in ["../.zshrc", "/etc/hosts", "a/../../b", "", "."] {
            assert_eq!(place(root, path), None, "{path:?}");
        }
    }

    #[test]
    fn the_folder_is_named_after_the_option() {
        assert_eq!(
            folder_name("AWS ECS Fargate + Terraform"),
            "aws-ecs-fargate-terraform-files"
        );
        assert_eq!(folder_name("…"), "files");
    }
}
