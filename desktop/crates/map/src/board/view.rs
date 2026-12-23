//! The board on screen: where one looks, what the pointer is on, and what the hand does to it.

use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Bounds, Context, CursorStyle, EventEmitter, FocusHandle, Focusable, HitboxBehavior,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement as _, PinchEvent, Pixels, Point, Render, ScrollEvent, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, canvas, div, px,
};
use gpui_component::h_flex;
use sdi_ui::icons;
use sdi_ui::parts::{icon_button, tip};
use sdi_ui::theme::{self, dp, palette};

use super::geometry::{Pt, pt};
use super::light::Lights;
use super::paint;
use super::scene::Scene;
use super::viewport::{Fit, Viewport};

const GLIDE: Duration = Duration::from_millis(240);
/// Further than this a press is a drag.
const DRAG: f32 = 4.;
/// One press of a zoom button.
const STEP: f32 = 1.25;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BoardEvent {
    /// A node was pressed, or the ground.
    Pressed(Option<usize>),
    /// Pressed twice, or Enter on the selected one.
    Opened(usize),
    /// Backspace: one step out.
    Left,
}

struct Drag {
    from: Point<Pixels>,
    view: Viewport,
    /// It is a press until the hand moves.
    moved: bool,
}

struct Glide {
    from: Viewport,
    to: Viewport,
    since: Instant,
}

pub struct Board {
    scene: Rc<Scene>,
    view: Viewport,
    /// In design pixels; known after the first frame.
    size: Pt,
    origin: Point<Pixels>,
    /// Somebody looked around: a new size of the window does not fit the drawing again.
    moved: bool,
    fit: Fit,
    chosen: Option<usize>,
    kept: Vec<usize>,
    under: Option<usize>,
    drag: Option<Drag>,
    glide: Option<Glide>,
    focus: FocusHandle,
}

impl EventEmitter<BoardEvent> for Board {}

impl Focusable for Board {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Board {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            scene: Rc::default(),
            view: Viewport::default(),
            size: Pt::default(),
            origin: Point::default(),
            moved: false,
            fit: Fit::default(),
            chosen: None,
            kept: Vec::new(),
            under: None,
            drag: None,
            glide: None,
            focus: cx.focus_handle(),
        }
    }

    pub fn scene(&self) -> &Rc<Scene> {
        &self.scene
    }

    /// Shows another drawing from its beginning.
    pub fn show(&mut self, scene: Rc<Scene>, cx: &mut Context<Self>) {
        self.moved = false;
        self.fit = Fit::default();
        self.chosen = None;
        self.kept.clear();
        self.replace(scene, cx);
        self.refit();
    }

    /// The same drawing with something changed in it: one keeps looking at the same place.
    pub fn replace(&mut self, scene: Rc<Scene>, cx: &mut Context<Self>) {
        self.scene = scene;
        self.under = None;
        self.glide = None;
        if !self.moved {
            self.refit();
        }
        cx.notify();
    }

    /// Lights a node and what touches it; `kept` stays lit too.
    pub fn choose(&mut self, chosen: Option<usize>, kept: Vec<usize>, cx: &mut Context<Self>) {
        if self.chosen != chosen || self.kept != kept {
            self.chosen = chosen;
            self.kept = kept;
            cx.notify();
        }
    }

    /// Brings a node into view when it is not.
    pub fn reveal(&mut self, node: usize, cx: &mut Context<Self>) {
        let Some(area) = self.scene.nodes.get(node).map(|n| n.area) else {
            return;
        };
        let to = self.view.showing(area, self.size);
        if to != self.view {
            self.glide_to(to, cx);
        }
    }

    pub fn fit_whole(&mut self, cx: &mut Context<Self>) {
        self.moved = false;
        self.fit = Fit::Whole;
        self.glide_to(Viewport::fitted(self.scene.bounds, self.size, self.fit), cx);
    }

    fn zoom(&mut self, factor: f32, cx: &mut Context<Self>) {
        let middle = pt(self.size.x / 2., self.size.y / 2.);
        // From where it is going, so that quick presses add up.
        let from = self.glide.as_ref().map_or(self.view, |g| g.to);
        self.moved = true;
        self.glide_to(from.zoomed(middle, factor), cx);
    }

    fn glide_to(&mut self, to: Viewport, cx: &mut Context<Self>) {
        self.glide = Some(Glide {
            from: self.view,
            to,
            since: cx.background_executor().now(),
        });
        cx.notify();
    }

    fn look(&mut self, view: Viewport, cx: &mut Context<Self>) {
        self.moved = true;
        self.glide = None;
        self.view = view.held(self.scene.bounds, self.size);
        cx.notify();
    }

    fn refit(&mut self) {
        if self.size != Pt::default() {
            self.view = Viewport::fitted(self.scene.bounds, self.size, self.fit);
        }
    }

    /// Before each frame: the size the board got, and one step of a glide.
    fn measured(&mut self, bounds: Bounds<Pixels>, window: &Window, cx: &mut Context<Self>) {
        let zoom = theme::zoom(cx);
        let size = pt(
            f32::from(bounds.size.width) / zoom,
            f32::from(bounds.size.height) / zoom,
        );
        self.origin = bounds.origin;
        if self.size != size {
            let first = self.size == Pt::default();
            self.size = size;
            match self.chosen {
                // A panel that opens for a node takes room: the drawing stays where it is, and moves
                // only when the node would be behind the edge.
                Some(node) if !first => self.reveal(node, cx),
                _ if !self.moved => {
                    self.glide = None;
                    self.refit();
                }
                _ => {}
            }
        }
        if let Some(glide) = &self.glide {
            let now = cx.background_executor().now();
            let share = now.duration_since(glide.since).as_secs_f32() / GLIDE.as_secs_f32();
            self.view = glide.from.glide(glide.to, share);
            if share >= 1. {
                self.glide = None;
            } else {
                window.request_animation_frame();
            }
        }
    }

    /// Where a point of the window is on the board, in design pixels.
    fn spot(&self, at: Point<Pixels>, cx: &App) -> Pt {
        let (at, zoom) = (at - self.origin, theme::zoom(cx));
        pt(f32::from(at.x) / zoom, f32::from(at.y) / zoom)
    }

    fn node_at(&self, at: Point<Pixels>, cx: &App) -> Option<usize> {
        self.scene.node_at(self.view.to_drawing(self.spot(at, cx)))
    }

    fn pressed(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        self.glide = None;
        self.drag = Some(Drag {
            from: event.position,
            view: self.view,
            moved: false,
        });
        cx.notify();
    }

    fn dragged(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let zoom = theme::zoom(cx);
        let Some(drag) = &mut self.drag else {
            return;
        };
        let by = event.position - drag.from;
        let by = pt(f32::from(by.x) / zoom, f32::from(by.y) / zoom);
        drag.moved |= by.x.hypot(by.y) > DRAG;
        if drag.moved {
            let view = drag.view.moved(by);
            self.look(view, cx);
        }
    }

    fn released(&mut self, event: &MouseUpEvent, cx: &mut Context<Self>) {
        let Some(drag) = self.drag.take() else {
            return;
        };
        if !drag.moved {
            let node = self.node_at(event.position, cx);
            cx.emit(match node {
                Some(node) if event.click_count == 2 => BoardEvent::Opened(node),
                node => BoardEvent::Pressed(node),
            });
        }
        cx.notify();
    }

    fn hovered(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if self.drag.is_none() {
            let under = self.node_at(event.position, cx);
            if self.under != under {
                self.under = under;
                cx.notify();
            }
        }
    }

    fn scrolled(&mut self, event: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        let delta = event.delta.pixel_delta(window.line_height());
        let zoom = theme::zoom(cx);
        let by = pt(f32::from(delta.x) / zoom, f32::from(delta.y) / zoom);
        if event.modifiers.platform || event.modifiers.control {
            let at = self.spot(event.position, cx);
            self.look(self.view.zoomed(at, (by.y * 0.005).exp()), cx);
        } else {
            self.look(self.view.moved(by), cx);
        }
    }

    fn pinched(&mut self, event: &PinchEvent, cx: &mut Context<Self>) {
        let at = self.spot(event.position, cx);
        self.look(self.view.zoomed(at, (1. + event.delta).max(0.2)), cx);
    }

    fn typed(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        const FAR: f32 = 64.;
        if event.keystroke.modifiers.platform || event.keystroke.modifiers.control {
            return;
        }
        let by = match event.keystroke.key.as_str() {
            "left" => pt(FAR, 0.),
            "right" => pt(-FAR, 0.),
            "up" => pt(0., FAR),
            "down" => pt(0., -FAR),
            key => {
                match key {
                    "+" | "=" => self.zoom(STEP, cx),
                    "-" => self.zoom(1. / STEP, cx),
                    "f" => self.fit_whole(cx),
                    "escape" => cx.emit(BoardEvent::Pressed(None)),
                    "backspace" => cx.emit(BoardEvent::Left),
                    "enter" => match self.chosen {
                        Some(node) => cx.emit(BoardEvent::Opened(node)),
                        None => return,
                    },
                    _ => return,
                }
                cx.stop_propagation();
                return;
            }
        };
        cx.stop_propagation();
        self.look(self.view.moved(by), cx);
    }

    /// What the pointer rests on, in words: over the node, taking nothing from the board.
    fn hint(&self, cx: &App) -> Option<AnyElement> {
        let ix = self.under.filter(|_| self.drag.is_none())?;
        let node = self.scene.nodes.get(ix)?;
        let words = node.tip.clone()?;
        let zoom = theme::zoom(cx);
        let from = self.view.to_screen(pt(node.area.x, node.area.y));
        let long = |v: f32| px(v * zoom);
        Some(
            div()
                .id(SharedString::from(format!("hint-{}", node.id)))
                .absolute()
                .left(long(from.x))
                .top(long(from.y))
                .w(long(node.area.w * self.view.scale))
                .h(long(node.area.h * self.view.scale))
                .tooltip(tip(words))
                .into_any_element(),
        )
    }

    fn controls(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        h_flex()
            .id("board-controls")
            .absolute()
            .right(theme::LG)
            .bottom(theme::LG)
            .p(dp(2.))
            .gap(dp(1.))
            .rounded(theme::RADIUS_ROW)
            .border_1()
            .border_color(p.hairline)
            .bg(p.window)
            // A press beside a button is not one on the board under it.
            .occlude()
            .child(
                icon_button("zoom-out", icons::zoom_out(), "Smaller (−)")
                    .on_click(cx.listener(|this, _, _, cx| this.zoom(1. / STEP, cx))),
            )
            .child(
                icon_button("zoom-in", icons::zoom_in(), "Larger (+)")
                    .on_click(cx.listener(|this, _, _, cx| this.zoom(STEP, cx))),
            )
            .child(
                icon_button("fit", icons::fit(), "Show all of it (F)")
                    .on_click(cx.listener(|this, _, _, cx| this.fit_whole(cx))),
            )
            .into_any_element()
    }
}

impl Render for Board {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let board = cx.entity();
        let (measure, draw) = (board.clone(), board.clone());
        let picture = canvas(
            move |bounds, window, cx| {
                measure.update(cx, |this, cx| this.measured(bounds, window, cx));
                window.insert_hitbox(bounds, HitboxBehavior::Normal)
            },
            move |bounds, hitbox, window, cx| {
                let p = palette(cx);
                let (scene, view, lights, dragging, on_node) = {
                    let this = draw.read(cx);
                    let lights = Lights::new(&this.scene, this.chosen, this.under, &this.kept);
                    let moving = this.drag.as_ref().is_some_and(|d| d.moved);
                    (this.scene.clone(), this.view, lights, moving, this.under.is_some())
                };
                window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| {
                    paint::paint(&scene, view, &lights, bounds, &p, window, cx);
                });
                if dragging {
                    window.set_cursor_style(CursorStyle::ClosedHand, &hitbox);
                } else if on_node {
                    window.set_cursor_style(CursorStyle::PointingHand, &hitbox);
                }
                // The hand may leave the board while it drags: hear it wherever it is. Always, because
                // a quick press ends before there is a frame to begin listening in.
                let (moves, ends) = (draw.clone(), draw.clone());
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase.capture() && moves.read(cx).drag.is_some() {
                        moves.update(cx, |this, cx| this.dragged(event, cx));
                    }
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase.capture() && event.button == MouseButton::Left && ends.read(cx).drag.is_some() {
                        ends.update(cx, |this, cx| this.released(event, cx));
                    }
                });
            },
        )
        .size_full();
        div()
            .id("board")
            .relative()
            .size_full()
            .overflow_hidden()
            .track_focus(&self.focus)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event, window, cx| this.pressed(event, window, cx)),
            )
            .on_mouse_move(cx.listener(|this, event, _, cx| this.hovered(event, cx)))
            .on_hover(cx.listener(|this, inside, _, cx| {
                if !inside && this.under.take().is_some() {
                    cx.notify();
                }
            }))
            .on_scroll(cx.listener(|this, event, window, cx| this.scrolled(event, window, cx)))
            .on_pinch(cx.listener(|this, event, _, cx| this.pinched(event, cx)))
            .on_key_down(cx.listener(|this, event, _, cx| this.typed(event, cx)))
            .child(picture)
            .children(self.hint(cx))
            .child(self.controls(cx))
    }
}
