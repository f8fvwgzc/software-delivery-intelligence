//! ⌘K: go to any page or project, or search the knowledge.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, KeyBinding,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window,
    actions, div,
};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::{Icon, WindowExt as _, h_flex, v_flex};
use sdi_client::models::{Project, Role};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{Menu, ProjectTab, Query, Route, app, can, go, icons};

use crate::sidebar::{all_projects, icon_of, settings_menu, short_name};

actions!(search, [Open, Up, Down]);

const CONTEXT: &str = "GoTo";
/// Lines shown at once.
const MOST: usize = 9;

pub fn bind_keys(cx: &mut App) {
    // Global: it works wherever the focus is, and while nothing has it. Deferred, because the key
    // is still being handled by the window.
    cx.on_action(|_: &Open, cx| {
        cx.defer(|cx| {
            if let Some(window) = cx.active_window().or_else(|| cx.windows().first().copied()) {
                let _ = window.update(cx, |_, window, cx| open(window, cx));
            }
        });
    });
    cx.bind_keys([
        KeyBinding::new("cmd-k", Open, None),
        KeyBinding::new("up", Up, Some(CONTEXT)),
        KeyBinding::new("down", Down, Some(CONTEXT)),
    ]);
}

pub fn open(window: &mut Window, cx: &mut App) {
    if window.has_active_dialog(cx) || app(cx).read(cx).workspace().is_none() {
        return;
    }
    let view = cx.new(|cx| GoTo::new(window, cx));
    view.read(cx)
        .input
        .clone()
        .update(cx, |input, cx| input.focus(window, cx));
    window.open_dialog(cx, move |dialog, _, cx| {
        dialog
            .width(theme::to_px(dp(540.), cx))
            .margin_top(theme::to_px(dp(96.), cx))
            .close_button(false)
            .p_0()
            .child(view.clone())
    });
}

struct Target {
    icon: Icon,
    label: SharedString,
    /// Where it is, at the right.
    of: SharedString,
    route: Route,
}

struct GoTo {
    input: Entity<InputState>,
    projects: Entity<Query<Vec<Project>>>,
    chosen: usize,
    _subscriptions: Vec<Subscription>,
}

impl GoTo {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Go to a page or a project, or search"));
        let projects = all_projects(cx);
        let subscriptions = vec![
            cx.observe(&projects, |_, _, cx| cx.notify()),
            cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    this.chosen = 0;
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => this.follow(this.chosen, window, cx),
                _ => {}
            }),
        ];
        Self {
            input,
            projects,
            chosen: 0,
            _subscriptions: subscriptions,
        }
    }

    fn targets(&self, cx: &App) -> Vec<Target> {
        let typed = self.input.read(cx).value().trim().to_owned();
        let mut all = Vec::new();
        for project in self.projects.read(cx).value().into_iter().flat_map(|p| p.iter()) {
            all.push(Target {
                icon: icons::repository(),
                label: short_name(project),
                of: "Project".into(),
                route: ProjectTab::Understanding.of(project.id.clone()),
            });
        }
        all.extend(pages(can(Role::Admin, cx)));
        // The pages of the project that is open, and of any once its name is typed.
        let here = app(cx).read(cx).route.in_project().map(|(id, _)| id.clone());
        for project in self.projects.read(cx).value().into_iter().flat_map(|p| p.iter()) {
            if here.as_ref().is_none_or(|id| *id != project.id) && typed.is_empty() {
                continue;
            }
            all.extend(ProjectTab::all().map(|tab| Target {
                icon: icon_of(&tab.of(project.id.clone())),
                label: tab.label().into(),
                of: short_name(project),
                route: tab.of(project.id.clone()),
            }));
        }
        let mut found: Vec<(usize, Target)> = all
            .into_iter()
            .filter_map(|t| rank(&typed, &t.label, &t.of).map(|rank| (rank, t)))
            .collect();
        found.sort_by_key(|(rank, _)| *rank);
        let mut found: Vec<Target> = found.into_iter().take(MOST).map(|(_, t)| t).collect();
        if !typed.is_empty() {
            found.push(Target {
                icon: icons::search(),
                label: format!("Search the knowledge for “{typed}”").into(),
                of: "Search".into(),
                route: Route::Search { query: typed.into() },
            });
        }
        found
    }

    fn follow(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(target) = self.targets(cx).into_iter().nth(ix) {
            window.close_dialog(cx);
            go(target.route, cx);
        }
    }

    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let n = self.targets(cx).len().max(1) as isize;
        self.chosen = (self.chosen as isize + by).rem_euclid(n) as usize;
        cx.notify();
    }
}

/// Every page that belongs to no project.
fn pages(admin: bool) -> Vec<Target> {
    let main = Route::MAIN.into_iter().flat_map(|route| match route.views() {
        views if views.is_empty() => vec![route],
        views => views,
    });
    let settings = settings_menu(admin).into_iter().flatten();
    let target = |route: Route| {
        let label = if route == Route::Settings {
            "Settings".into()
        } else {
            route.title()
        };
        let of = match route.menu() {
            Menu::Settings => "Settings".into(),
            _ => route.menu_entry().menu_label(),
        };
        let of = if of == label { SharedString::default() } else { of };
        Target {
            icon: icon_of(&route),
            label,
            of,
            route,
        }
    };
    main.chain([Route::Projects, Route::Connect])
        .chain(settings)
        .map(target)
        .collect()
}

/// How well a target fits what was typed, best first; `None` when it does not. Every word that was
/// typed must be somewhere in it.
fn rank(typed: &str, label: &str, of: &str) -> Option<usize> {
    let (typed, label, of) = (typed.to_lowercase(), label.to_lowercase(), of.to_lowercase());
    if typed.is_empty() {
        return Some(0);
    }
    if label.starts_with(&typed) {
        return Some(0);
    }
    let whole = format!("{of} {label}");
    if !typed.split_whitespace().all(|word| whole.contains(word)) {
        return None;
    }
    Some(if label.contains(&typed) { 1 } else { 2 })
}

impl Render for GoTo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let targets = self.targets(cx);
        let chosen = self.chosen.min(targets.len().saturating_sub(1));
        let rows: Vec<AnyElement> = targets
            .into_iter()
            .enumerate()
            .map(|(ix, target)| {
                h_flex()
                    .id(("target", ix))
                    .w_full()
                    .h(dp(32.))
                    .px(theme::MD)
                    .gap(dp(10.))
                    .rounded(theme::RADIUS_BUTTON)
                    .cursor_pointer()
                    .when(ix == chosen, |s| s.bg(p.selected))
                    .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                        if *over && this.chosen != ix {
                            this.chosen = ix;
                            cx.notify();
                        }
                    }))
                    .child(
                        target
                            .icon
                            .size(theme::ICON)
                            .text_color(if ix == chosen { p.ink } else { p.dim }),
                    )
                    .child(div().flex_1().min_w_0().truncate().child(target.label))
                    .child(
                        div()
                            .flex_none()
                            .text_size(theme::CAPTION)
                            .text_color(p.dim)
                            .child(target.of),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| this.follow(ix, window, cx)))
                    .into_any_element()
            })
            .collect();
        v_flex()
            .key_context(CONTEXT)
            .on_action(cx.listener(|this, _: &Up, _, cx| this.step(-1, cx)))
            .on_action(cx.listener(|this, _: &Down, _, cx| this.step(1, cx)))
            .w_full()
            .text_size(theme::BODY)
            .child(
                h_flex()
                    .w_full()
                    .h(dp(44.))
                    .px(theme::LG)
                    .gap(dp(10.))
                    .border_b_1()
                    .border_color(p.hairline)
                    .child(icons::search().size(theme::ICON).text_color(p.dim))
                    .child(
                        Input::new(&self.input)
                            .appearance(false)
                            .text_size(theme::HEADING)
                            .flex_1(),
                    ),
            )
            .child(v_flex().w_full().p(theme::SM).gap(gpui::px(1.)).children(rows))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_start_of_a_name_wins_and_every_word_must_be_there() {
        assert_eq!(rank("pi", "Pipeline", "web"), Some(0));
        assert_eq!(rank("web pipe", "Pipeline", "web"), Some(2));
        assert_eq!(rank("line", "Pipeline", "web"), Some(1));
        assert_eq!(rank("web zzz", "Pipeline", "web"), None);
        assert_eq!(rank("", "Anything", ""), Some(0));
    }
}
