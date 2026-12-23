//! The tree at the left: only the lines that can be seen are drawn, so any repository scrolls well.

use std::ops::Range;
use std::sync::Arc;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Context, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, ScrollStrategy,
    StatefulInteractiveElement as _, Styled as _, Window, div, uniform_list,
};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::{h_flex, v_flex};
use sdi_ui::parts::search_box;
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{Route, go, icons};

use super::FilesView;
use super::tree::{Tree, parent};
use crate::panes::bar;

/// How far each folder moves what is in it to the right.
const STEP: f32 = 12.;

impl FilesView {
    pub(super) fn list(&self, tree: &Arc<Tree>, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let nothing = self.lines.is_empty().then(|| {
            div()
                .px(theme::MD)
                .py(theme::MD)
                .text_size(theme::CAPTION)
                .text_color(p.dim)
                .child("No file matches")
        });
        let lines = uniform_list(
            "files",
            self.lines.len(),
            cx.processor(|this, range: Range<usize>, _, cx| {
                let Some(tree) = this.tree.value(cx) else {
                    return Vec::new();
                };
                range.filter_map(|at| this.line(&tree, at, cx)).collect()
            }),
        )
        .size_full()
        .px(dp(6.))
        .py(dp(6.))
        .track_scroll(&self.scroll);
        let cut = tree.truncated.then(|| {
            div()
                .flex_none()
                .px(theme::MD)
                .py(theme::SM)
                .border_t_1()
                .border_color(p.hairline)
                .text_size(theme::CAPTION)
                .text_color(p.dim)
                .child("The repository is so large that GitHub left files out of this list. Links to them still open.")
        });
        v_flex()
            .size_full()
            .child(bar(cx).px(theme::SM).child(search_box(&self.search, cx)))
            .children(nothing)
            .child(
                div()
                    .id("tree")
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .track_focus(&self.focus)
                    .on_key_down(cx.listener(Self::key))
                    .child(lines)
                    .vertical_scrollbar(&self.scroll),
            )
            .children(cut)
            .into_any_element()
    }

    fn line(&self, tree: &Tree, at: usize, cx: &mut Context<Self>) -> Option<AnyElement> {
        let p = palette(cx);
        let node = tree.nodes.get(*self.lines.get(at)?)?;
        let on = node.path == self.path;
        let open = node.is_dir && (self.open.contains(&node.path) || self.lines_are_found(cx));
        let arrow = node.is_dir.then(|| {
            let icon = if open { icons::down() } else { icons::forward() };
            icon.size(theme::ICON_INLINE).text_color(p.dim)
        });
        let line = h_flex()
            .id(("file", at))
            .w_full()
            .h(dp(25.))
            .pl(dp(6. + STEP * node.depth as f32))
            .pr(theme::SM)
            .gap(theme::XS)
            .rounded(theme::RADIUS_BUTTON)
            .text_size(theme::BODY)
            .cursor_pointer()
            .map(|s| match (on, self.at == Some(at)) {
                (true, _) => s.bg(p.selected),
                (false, true) => s.bg(p.hover),
                _ => s.hover(move |s| s.bg(p.hover)),
            })
            .child(div().flex_none().size(theme::ICON_INLINE).children(arrow))
            .child(div().min_w_0().truncate().child(node.name.clone()))
            .on_click(cx.listener(move |this, _, window, cx| {
                window.focus(&this.focus, cx);
                this.at = Some(at);
                this.enter(cx);
            }));
        Some(line.into_any_element())
    }

    /// While something is typed the tree is what was found, all of it open.
    fn lines_are_found(&self, cx: &gpui::App) -> bool {
        !self.search.read(cx).value().trim().is_empty()
    }

    /// A folder opens or closes, a file is shown.
    fn enter(&mut self, cx: &mut Context<Self>) {
        let Some(tree) = self.tree.value(cx) else { return };
        let Some(node) = self.at.and_then(|at| tree.nodes.get(*self.lines.get(at)?)) else {
            return;
        };
        if !node.is_dir {
            go(Route::code(self.id.clone(), node.path.clone()), cx);
        } else if !self.lines_are_found(cx) {
            if !self.open.remove(&node.path) {
                self.open.insert(node.path.clone());
            }
            self.relist(cx);
        }
    }

    /// Up and down move, right and left open and close, return shows the file.
    fn key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some(tree) = self.tree.value(cx).filter(|_| !self.lines.is_empty()) else {
            return;
        };
        let at = self.at.unwrap_or(0).min(self.lines.len() - 1);
        let node = &tree.nodes[self.lines[at]];
        let is_open = self.open.contains(&node.path);
        let to = match event.keystroke.key.as_str() {
            "up" => at.saturating_sub(1),
            "down" => (at + 1).min(self.lines.len() - 1),
            "right" if node.is_dir && !is_open => {
                self.at = Some(at);
                return self.enter(cx);
            }
            "left" if node.is_dir && is_open => {
                self.at = Some(at);
                return self.enter(cx);
            }
            "left" => {
                let over = parent(&node.path);
                let place = self.lines.iter().position(|ix| tree.nodes[*ix].path == over);
                place.unwrap_or(at)
            }
            "enter" => {
                self.at = Some(at);
                return self.enter(cx);
            }
            _ => return,
        };
        cx.stop_propagation();
        self.at = Some(to);
        self.scroll.scroll_to_item(to, ScrollStrategy::Nearest);
        cx.notify();
    }
}
