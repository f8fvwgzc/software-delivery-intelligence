//! The Mermaid source, with the drawing beside it that follows every letter.

use std::rc::Rc;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable, InteractiveElement as _, IntoElement, KeyDownEvent,
    ParentElement as _, Render, SharedString, Styled as _, Subscription, Window, div,
};
use gpui_component::button::ButtonVariants as _;
use gpui_component::input::{Editor, EditorState, InputEvent};
use gpui_component::{Disableable as _, h_flex, v_flex};
use sdi_client::models::{Diagram, DiagramKind, Role, UpdateDiagramRequest};
use sdi_ui::parts::{Off as _, button, primary};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{Family, Query, Work, Working, needs, toast, touch};

use super::draw::draw;
use super::mermaid;
use crate::board::text::Ruler;
use crate::board::{Board, BoardEvent};

const SAVE: &str = "save";

pub struct Source {
    id: SharedString,
    diagram: Entity<Query<Diagram>>,
    editor: Entity<EditorState>,
    /// What the server has.
    saved: SharedString,
    board: Entity<Board>,
    trouble: Option<SharedString>,
    /// Why the server did not take it.
    error: Option<SharedString>,
    ruler: Ruler,
    work: Work,
    _subscriptions: Vec<Subscription>,
}

impl Working for Source {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

impl Focusable for Source {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.editor.focus_handle(cx)
    }
}

impl Source {
    pub fn new(id: SharedString, diagram: Entity<Query<Diagram>>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| EditorState::new(window, cx).language("text"));
        let board = cx.new(Board::new);
        let subscriptions = vec![
            cx.observe_in(&diagram, window, |this, _, window, cx| this.follow(window, cx)),
            cx.subscribe(&editor, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.error = None;
                    this.redraw(cx);
                }
            }),
            // Selecting shows what is joined; there is no room for a panel here.
            cx.subscribe(&board, |_, board, event, cx| {
                if let BoardEvent::Pressed(thing) = event {
                    let thing = *thing;
                    board.update(cx, |board, cx| board.choose(thing, Vec::new(), cx));
                }
            }),
        ];
        let mut this = Self {
            id,
            diagram,
            editor,
            saved: SharedString::default(),
            board,
            trouble: None,
            error: None,
            ruler: Ruler::new(cx),
            work: Work::default(),
            _subscriptions: subscriptions,
        };
        // One looks here to see what a change does, wherever it is.
        this.board.update(cx, |board, cx| board.fit_whole(cx));
        this.follow(window, cx);
        this
    }

    /// Takes a new source over, but never over what somebody is writing.
    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let source = self.diagram.read(cx).value().and_then(|d| d.mermaid.clone());
        let Some(source) = source.map(SharedString::from).filter(|s| *s != self.saved) else {
            return;
        };
        let untouched = !self.is_changed(cx);
        self.saved = source;
        if untouched {
            self.reset(window, cx);
        }
        cx.notify();
    }

    pub fn is_changed(&self, cx: &App) -> bool {
        self.editor.read(cx).value() != self.saved
    }

    fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let saved = self.saved.clone();
        self.editor.update(cx, |editor, cx| editor.set_value(saved, window, cx));
        self.error = None;
        self.redraw(cx);
    }

    /// While a line is half written the last drawing stays.
    fn redraw(&mut self, cx: &mut Context<Self>) {
        let kind = self.diagram.read(cx).value().map_or(DiagramKind::Custom, |d| d.kind);
        match mermaid::read_kept(&self.editor.read(cx).value(), kind) {
            Ok(chart) => {
                self.trouble = None;
                let scene = Rc::new(draw(&chart, &self.ruler));
                self.board.update(cx, |board, cx| board.replace(scene, cx));
            }
            Err(trouble) => self.trouble = Some(trouble.told().into()),
        }
        cx.notify();
    }

    /// What cannot be drawn is not kept: everybody else would find an empty page.
    fn can_save(&self, cx: &App) -> bool {
        self.trouble.is_none() && self.is_changed(cx)
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_save(cx) || needs(Role::Member, cx).is_some() {
            return;
        }
        self.error = None;
        let id = self.id.clone();
        let body = UpdateDiagramRequest {
            mermaid: Some(self.editor.read(cx).value().to_string()),
            ..UpdateDiagramRequest::default()
        };
        self.act_or(
            SAVE,
            move |api| api.update_diagram(&id, &body),
            |this, diagram, window, cx| {
                this.saved = diagram.mermaid.clone().unwrap_or_default().into();
                this.diagram.update(cx, |query, cx| query.put(diagram, cx));
                touch([Family::Diagrams], cx);
                toast::ok("Saved: the drawing follows the source now", window, cx);
            },
            |this, error, _, _| this.error = Some(error.to_string().into()),
            window,
            cx,
        );
    }

    /// What is wrong or what saving does, and the two buttons.
    fn foot(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = palette(cx);
        let changed = self.is_changed(cx);
        let ours = self.diagram.read(cx).value().is_some_and(|d| d.source != "mermaid");
        let wrong = self.error.clone().or_else(|| self.trouble.clone());
        let words: SharedString = match &wrong {
            Some(wrong) => wrong.clone(),
            None if changed && ours => "Once saved, the drawing follows this source, no longer the scan.".into(),
            None => SharedString::default(),
        };
        let reset = changed.then(|| {
            button("reset", "Reset")
                .ghost()
                .on_click(cx.listener(|this, _, window, cx| this.reset(window, cx)))
        });
        let save = primary("save", "Save")
            .loading(self.work.is(SAVE))
            .disabled(!self.can_save(cx))
            .on_click(cx.listener(|this, _, window, cx| this.save(window, cx)))
            .off(needs(Role::Member, cx));
        h_flex()
            .flex_none()
            .w_full()
            .min_h(dp(48.))
            .px(theme::MD)
            .py(theme::SM)
            .gap(theme::SM)
            .border_t_1()
            .border_color(p.hairline)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(theme::CAPTION)
                    .text_color(if wrong.is_some() { p.bad } else { p.dim })
                    .child(words),
            )
            .children(reset)
            .child(save)
    }
}

impl Render for Source {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let empty = self.board.read(cx).scene().is_empty();
        h_flex()
            .size_full()
            .items_stretch()
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.modifiers.platform && event.keystroke.key == "s" {
                    cx.stop_propagation();
                    this.save(window, cx);
                }
            }))
            .child(
                v_flex()
                    .w(gpui::relative(0.46))
                    .flex_none()
                    .h_full()
                    .border_r_1()
                    .border_color(p.hairline)
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .font_family(theme::mono(cx))
                            .text_size(theme::CAPTION)
                            .child(Editor::new(&self.editor).appearance(false).size_full()),
                    )
                    .child(self.foot(cx)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .when(!empty, |s| s.child(self.board.clone())),
            )
    }
}
