//! Words that are read: markdown, code, patches, and the tooltip.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AnyView, App, AppContext as _, Context, Div, ElementId, EmptyView, Entity, InteractiveElement as _,
    IntoElement, ParentElement as _, Rems, Render, SharedString, Stateful, StatefulInteractiveElement as _,
    Styled as _, StyledText, Window, div, relative,
};
use gpui_component::diff::{Diff, DiffFile, DiffMode, DiffState};
use gpui_component::input::{Editor, EditorState};
use gpui_component::text::{TextView, TextViewStyle};
use gpui_component::tooltip::Tooltip;

use crate::theme::{self, dp, palette};

/// A tooltip that wraps.
pub fn tip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = text.into();
    move |window, cx| {
        Tooltip::new(text.clone())
            .max_w(theme::to_px(dp(380.), cx))
            .build(window, cx)
    }
}

/// One line that is cut where there is no room, and only then whole in a tooltip.
pub fn line(text: impl Into<SharedString>) -> Stateful<Div> {
    let text: SharedString = text.into();
    let shown = StyledText::new(text.clone());
    let layout = shown.layout().clone();
    let whole = tip(text.clone());
    div()
        .id(ElementId::from(SharedString::from(format!("line-{text}"))))
        .min_w_0()
        .truncate()
        .child(shown)
        .tooltip(move |window, cx| {
            // What was drawn ends in dots when it was cut.
            if layout.text() == text.as_ref() {
                cx.new(|_| EmptyView).into()
            } else {
                whole(window, cx)
            }
        })
}

/// Paths, ids, commits: monospace at the size of a caption.
pub fn mono(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .font_family(theme::mono(cx))
        .text_size(theme::CAPTION)
        .child(text.into())
}

/// The renderer reads what stands between two dollar signs as a formula, and here they are prices:
/// every `$` outside of code is escaped.
fn plain_dollars(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    let mut fence: Option<&str> = None;
    for line in text.split_inclusive('\n') {
        let start = line.trim_start();
        let mark = ["```", "~~~"].into_iter().find(|mark| start.starts_with(mark));
        match (fence, mark) {
            (None, Some(_)) => fence = mark,
            (Some(open), Some(mark)) if open == mark => fence = None,
            (Some(_), _) => {}
            (None, None) => {
                // Between backticks is code: every second piece, when the last one is closed.
                let pieces: Vec<&str> = line.split('`').collect();
                let closed = pieces.len() - usize::from(pieces.len().is_multiple_of(2));
                for (ix, piece) in pieces.iter().enumerate() {
                    if ix > 0 {
                        out.push('`');
                    }
                    if ix % 2 == 1 && ix < closed {
                        out.push_str(piece);
                    } else {
                        out.push_str(&piece.replace("\\$", "$").replace('$', "\\$"));
                    }
                }
                continue;
            }
        }
        out.push_str(line);
    }
    out
}

/// Markdown as the server or a model wrote it. Links open in the browser; pictures are not fetched,
/// because that would tell their server who reads what.
pub fn markdown(id: impl Into<ElementId>, text: impl Into<SharedString>, cx: &App) -> AnyElement {
    let p = palette(cx);
    div()
        .w_full()
        .min_w_0()
        .text_size(theme::BODY)
        .line_height(relative(1.6))
        .text_color(p.ink)
        .child(
            TextView::markdown(id, plain_dollars(&text.into()))
                .style(TextViewStyle::default())
                .selectable(true),
        )
        .into_any_element()
}

/// A piece of code in a box of its own, coloured by its language and selectable. For whole files
/// see [`CodeView`].
pub fn code_block(id: impl Into<ElementId>, text: &str, language: &str, cx: &App) -> AnyElement {
    // A fence longer than any in the text, so that markdown in it stays code.
    let longest = text
        .lines()
        .map(|l| l.trim_start().chars().take_while(|c| *c == '`').count())
        .max()
        .unwrap_or(0);
    let fence = "`".repeat(longest.max(2) + 1);
    markdown(id, format!("{fence}{language}\n{}\n{fence}", text.trim_end()), cx)
}

/// The highlighter's name of a file's language, by its name.
pub fn language_of(path: &str) -> &'static str {
    let name = path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase();
    match name.as_str() {
        "dockerfile" | "makefile" | "justfile" => return "bash",
        "cargo.lock" | "uv.lock" | "poetry.lock" => return "toml",
        _ => {}
    }
    match name.rsplit_once('.').map(|(_, ext)| ext).unwrap_or_default() {
        "rs" => "rust",
        "ts" | "mts" | "cts" => "typescript",
        "tsx" => "tsx",
        "js" | "mjs" | "cjs" | "jsx" => "javascript",
        "json" | "jsonc" | "webmanifest" => "json",
        "py" | "pyi" => "python",
        "go" => "go",
        "java" | "kt" => "java",
        "sh" | "bash" | "zsh" | "env" | "dockerfile" => "bash",
        "yml" | "yaml" => "yaml",
        "toml" => "toml",
        "md" | "mdx" => "markdown",
        "html" | "htm" | "vue" | "svelte" => "html",
        "css" | "scss" | "less" => "css",
        "sql" => "sql",
        _ => "text",
    }
}

/// A whole file, read only: line numbers, colours, selection, any length.
pub struct CodeView {
    editor: Entity<EditorState>,
    text: SharedString,
    language: &'static str,
}

impl CodeView {
    pub fn new(
        text: impl Into<SharedString>,
        language: &'static str,
        window: &mut Window,
        cx: &mut App,
    ) -> Entity<Self> {
        let text: SharedString = text.into();
        let editor = cx.new(|cx| {
            EditorState::new(window, cx)
                .language(language)
                .default_value(text.clone())
        });
        cx.new(|_| Self { editor, text, language })
    }

    /// Shows another text.
    pub fn show(&mut self, text: SharedString, language: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        if self.text == text && self.language == language {
            return;
        }
        self.editor = cx.new(|cx| {
            EditorState::new(window, cx)
                .language(language)
                .default_value(text.clone())
        });
        (self.text, self.language) = (text, language);
        cx.notify();
    }
}

impl Render for CodeView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .font_family(theme::mono(cx))
            .text_size(theme::CAPTION)
            .child(Editor::new(&self.editor).readonly(true).appearance(false).size_full())
    }
}

/// A patch with colours, line numbers and folded context. As high as its lines up to `max`.
pub struct PatchView {
    state: Entity<DiffState>,
    lines: usize,
    max: Rems,
}

impl PatchView {
    /// Two texts of one file against each other; an empty one is a file that is not there.
    pub fn between(path: &str, old: &str, new: &str, max: Rems, cx: &mut App) -> Option<Entity<Self>> {
        let name = |side: &str, text: &str| {
            if text.is_empty() {
                "/dev/null".into()
            } else {
                format!("{side}/{path}")
            }
        };
        let diff = similar::TextDiff::from_lines(old, new);
        let patch = diff
            .unified_diff()
            .context_radius(3)
            .header(&name("a", old), &name("b", new))
            .to_string();
        Self::parse(&patch, max, cx)
    }

    /// A unified patch of any number of files; `None` when it cannot be read as one.
    pub fn parse(patch: &str, max: Rems, cx: &mut App) -> Option<Entity<Self>> {
        let files = DiffFile::parse(patch).ok().filter(|files| !files.is_empty())?;
        Some(Self::of(files, max, cx))
    }

    fn of(files: Vec<DiffFile>, max: Rems, cx: &mut App) -> Entity<Self> {
        let lines = files.iter().map(|f| f.source_lines().count() + 2).sum();
        let state = cx.new(|cx| DiffState::new(files, cx).with_mode(DiffMode::Unified));
        cx.new(|_| Self { state, lines, max })
    }
}

impl Render for PatchView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        const LINE: Rems = dp(19.);
        div()
            .w_full()
            .h(Rems((LINE.0 * self.lines as f32).min(self.max.0)))
            .font_family(theme::mono(cx))
            .text_size(theme::CAPTION)
            .when(self.lines == 0, |s| s.child("No changes"))
            .child(Diff::new(&self.state))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prices_are_no_formula_and_code_keeps_its_variables() {
        assert_eq!(plain_dollars("from **$80** to $62"), "from **\\$80** to \\$62");
        assert_eq!(plain_dollars("already \\$5"), "already \\$5");
        assert_eq!(plain_dollars("`echo $HOME` costs $1"), "`echo $HOME` costs \\$1");
        assert_eq!(plain_dollars("a ` alone and $1"), "a ` alone and \\$1");
        let code = "```sh\necho $HOME `x`\n```\n";
        assert_eq!(plain_dollars(&format!("{code}$2\n")), format!("{code}\\$2\n"));
    }

    #[test]
    fn languages_are_known_by_name_and_ending() {
        for (path, language) in [
            ("src/main.rs", "rust"),
            ("deploy/docker/Dockerfile", "bash"),
            ("web/App.tsx", "tsx"),
            ("Cargo.lock", "toml"),
            (".github/workflows/ci.yml", "yaml"),
            ("LICENSE", "text"),
        ] {
            assert_eq!(language_of(path), language, "{path}");
        }
    }
}
