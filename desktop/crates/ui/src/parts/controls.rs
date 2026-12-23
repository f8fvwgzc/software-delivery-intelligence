//! Things that are pressed. All buttons are 26 high; which one it is says how much it
//! matters: one [`primary`] on a page at most, [`button`] for the rest, [`ghost`] in rows
//! and heads of frames, [`danger`] only inside a dialog that asks.

use std::rc::Rc;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClickEvent, ElementId, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Input, InputState};
use gpui_component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_component::tab::{Tab, TabBar};
use gpui_component::{Disableable as _, Icon, Sizable as _, h_flex, v_flex};

use super::text::tip;
use crate::theme::{self, dp, palette};
use crate::{Route, go, icons, words};

const HEIGHT: gpui::Rems = dp(26.);

fn base(id: impl Into<ElementId>) -> Button {
    Button::new(id).h(HEIGHT).px(dp(10.)).text_size(theme::BODY)
}

/// The usual button: a thin line around white.
pub fn button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
    base(id).label(label).outline()
}

/// The one thing a page or a dialog is for.
pub fn primary(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
    base(id).label(label).primary()
}

/// No ground until the pointer is over it.
pub fn ghost(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
    base(id).label(label).ghost()
}

/// It destroys something. In dialogs only.
pub fn danger(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
    base(id).label(label).danger()
}

/// Only an icon; the words are its tooltip and its name.
pub fn icon_button(id: impl Into<ElementId>, icon: Icon, words: impl Into<SharedString>) -> Button {
    Button::new(id)
        .icon(icon.size(theme::ICON))
        .ghost()
        .size(HEIGHT)
        .tooltip(words.into())
}

/// Turns a control off and says why.
pub trait Off: Sized {
    /// `why` is the tooltip of the control while it is off; `None` leaves it on.
    fn off(self, why: Option<SharedString>) -> AnyElement;
}

impl Off for Button {
    fn off(self, why: Option<SharedString>) -> AnyElement {
        match why {
            None => self.into_any_element(),
            // A disabled button hears no pointer: the box around it does.
            Some(why) => div()
                .id(ElementId::from(SharedString::from(format!("off-{why}"))))
                .flex_none()
                .child(self.disabled(true))
                .tooltip(tip(why))
                .into_any_element(),
        }
    }
}

/// Words that lead to a place in the app.
pub fn link(route: Route, words: impl Into<SharedString>, cx: &App) -> AnyElement {
    let p = palette(cx);
    let (words, ink) = (words.into(), p.accent_hover);
    div()
        .id(ElementId::from(SharedString::from(format!("link-{}", route.path()))))
        .min_w_0()
        .truncate()
        .text_color(p.accent)
        .cursor_pointer()
        .hover(move |s| s.text_color(ink).underline())
        .child(words)
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            go(route.clone(), cx);
        })
        .into_any_element()
}

/// Words that do something here, drawn like a [`link`], which can only lead to a page.
pub fn does(
    id: &'static str,
    words: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let p = palette(cx);
    let ink = p.accent_hover;
    div()
        .id(id)
        .flex_none()
        .text_color(p.accent)
        .cursor_pointer()
        .hover(move |s| s.text_color(ink).underline())
        .child(words.into())
        .on_click(on_click)
        .into_any_element()
}

/// Words that open a page in the browser, with the arrow that says so.
pub fn open_url(url: impl Into<SharedString>, words: impl Into<SharedString>, cx: &App) -> AnyElement {
    let p = palette(cx);
    let (url, ink) = (url.into(), p.accent_hover);
    h_flex()
        .id(ElementId::from(SharedString::from(format!("url-{url}"))))
        .min_w_0()
        .gap(dp(3.))
        .text_color(p.accent)
        .cursor_pointer()
        .hover(move |s| s.text_color(ink).underline())
        .tooltip(tip(url.clone()))
        .child(div().min_w_0().truncate().child(words.into()))
        .child(icons::arrow_up_right().size(dp(12.)).flex_none())
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            cx.open_url(&url);
        })
        .into_any_element()
}

/// A choice of a few words in one control.
pub fn segmented(
    id: impl Into<ElementId>,
    labels: impl IntoIterator<Item = impl Into<SharedString>>,
    selected: usize,
    on_select: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> AnyElement {
    TabBar::new(id)
        .segmented()
        .small()
        .selected_index(selected)
        .on_click(move |ix, window, cx| on_select(*ix, window, cx))
        .children(labels.into_iter().map(|label| Tab::new().label(label)))
        .into_any_element()
}

/// The views of one page: words with a count and a line under the chosen one.
pub fn tabs(
    id: &'static str,
    tabs: impl IntoIterator<Item = (impl Into<SharedString>, Option<i64>)>,
    selected: usize,
    on_select: impl Fn(usize, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let p = palette(cx);
    let on_select = Rc::new(on_select);
    h_flex()
        .flex_none()
        .gap(theme::XL)
        .children(tabs.into_iter().enumerate().map(|(ix, (label, count))| {
            let (on, pick) = (ix == selected, on_select.clone());
            h_flex()
                .id((id, ix))
                .relative()
                .h(dp(28.))
                .gap(theme::ICON_GAP)
                .text_size(theme::BODY)
                .cursor_pointer()
                .text_color(if on { p.ink } else { p.dim })
                .when(!on, |s| s.hover(move |s| s.text_color(p.ink)))
                .child(label.into())
                .children(count.map(|n| {
                    div()
                        .text_size(theme::LABEL)
                        .text_color(p.dim)
                        .font_features(theme::tabular())
                        .child(words::number(n))
                }))
                .when(on, |s| {
                    s.child(
                        div()
                            .absolute()
                            .bottom_0()
                            .left_0()
                            .right_0()
                            .h(dp(1.5))
                            .rounded_full()
                            .bg(p.ink),
                    )
                })
                .on_click(move |_, window, cx| pick(ix, window, cx))
        }))
        .into_any_element()
}

/// One line of a [`dropdown`].
pub struct Pick {
    label: SharedString,
    chosen: bool,
    icon: Option<Icon>,
    danger: bool,
    disabled: bool,
    /// Why it is off, said under it.
    why: Option<SharedString>,
    pick: Rc<dyn Fn(&mut Window, &mut App)>,
}

impl Pick {
    pub fn new(label: impl Into<SharedString>, pick: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        Self {
            label: label.into(),
            chosen: false,
            icon: None,
            danger: false,
            disabled: false,
            why: None,
            pick: Rc::new(pick),
        }
    }

    /// It is the current one.
    pub fn chosen(mut self, chosen: bool) -> Self {
        self.chosen = chosen;
        self
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Off for a reason, such as the one of [`crate::needs`]; `None` leaves it on.
    pub fn off(mut self, why: Option<SharedString>) -> Self {
        self.disabled |= why.is_some();
        self.why = why;
        self
    }

    pub(super) fn item(&self) -> PopupMenuItem {
        let pick = self.pick.clone();
        let item = match self.why.clone() {
            None => PopupMenuItem::new(self.label.clone()),
            Some(why) => {
                let label = self.label.clone();
                PopupMenuItem::element(move |_, _| {
                    v_flex()
                        .py(theme::XS)
                        .max_w(dp(240.))
                        .child(label.clone())
                        .child(div().text_size(theme::LABEL).whitespace_normal().child(why.clone()))
                })
            }
        };
        item.checked(self.chosen)
            .disabled(self.disabled)
            .when_some(self.icon.clone(), |item, icon| item.icon(icon))
            .when(self.danger, PopupMenuItem::danger)
            .on_click(move |_: &ClickEvent, window, cx| pick(window, cx))
    }
}

/// A button that shows the current choice and opens the others.
pub fn dropdown(id: impl Into<ElementId>, current: impl Into<SharedString>, picks: Vec<Pick>) -> AnyElement {
    menu_of(base(id).label(current).outline().dropdown_caret(true), picks)
}

/// A button (often [`icon_button`] with `icons::more()`) that opens a menu of actions.
pub fn menu_button(button: Button, picks: Vec<Pick>) -> AnyElement {
    menu_of(button, picks)
}

fn menu_of(button: Button, picks: Vec<Pick>) -> AnyElement {
    let picks = Rc::new(picks);
    let checks = picks.iter().any(|p| p.chosen);
    button
        .dropdown_menu(move |menu, _, cx| {
            let menu = menu
                .min_w(theme::to_px(dp(160.), cx))
                .max_h(theme::to_px(dp(360.), cx))
                .scrollable(picks.len() > 10);
            picks
                .iter()
                .fold(menu, |menu, pick| menu.item(pick.item().checked(checks && pick.chosen)))
        })
        .into_any_element()
}

/// A field that filters what is under it.
pub fn search_box(state: &Entity<InputState>, cx: &App) -> AnyElement {
    let dim = palette(cx).dim;
    Input::new(state)
        .small()
        .h(HEIGHT)
        .w(dp(220.))
        .text_size(theme::BODY)
        .cleanable(true)
        .prefix(icons::search().size(theme::ICON_INLINE).text_color(dim))
        .into_any_element()
}
