//! The app's start: the window, the menus, the keys.
//!
//! Environment, for development: `SDI_SERVER` is the server instead of the one that was chosen,
//! `SDI_HOME` the folder for preferences and sessions, `SDI_SAMPLES` a folder of sample answers
//! that stands in for a server.

use std::path::PathBuf;

use gpui::{
    App, AppContext as _, Bounds, KeyBinding, Menu, MenuItem, QuitMode, TitlebarOptions, WindowBackgroundAppearance,
    WindowBounds, WindowOptions, actions, point, px, size,
};
use gpui_component::{Root, TitleBar};
use sdi_ui::{AppState, Route, app, go, theme};

use crate::shell::Shell;
use crate::{Screens, TheScreens, search, session};

actions!(
    sdi,
    [
        Quit,
        CloseWindow,
        Refresh,
        GoBack,
        GoForward,
        ToggleMenu,
        ToggleFullScreen,
        ZoomIn,
        ZoomOut,
        ZoomReset,
        ShowHome,
        ShowApprovals,
        ShowProposals,
        ShowExecutions,
        ShowReviews,
        ShowKnowledge,
        ShowProjects,
        ShowSettings,
        SignOut
    ]
);

/// What everything needs before a window opens.
pub(crate) fn install(cx: &mut App, screens: Screens, state: impl FnOnce(&mut App)) {
    cx.set_global(TheScreens(screens));
    gpui_component::init(cx);
    state(cx);
    let (look, zoom) = {
        let prefs = &app(cx).read(cx).prefs;
        (prefs.appearance, prefs.zoom.unwrap_or(1.))
    };
    theme::init(look, zoom, cx);
    search::bind_keys(cx);
    keys(cx);
}

/// Opens the app and runs it until its window is closed.
pub fn run(screens: Screens) {
    let application = gpui_platform::application()
        .with_assets(theme::Assets)
        .with_quit_mode(QuitMode::LastWindowClosed);
    application.run(move |cx: &mut App| {
        install(cx, screens, |cx| match std::env::var_os("SDI_SAMPLES") {
            Some(folder) => {
                AppState::install_samples(PathBuf::from(folder), Route::Overview, cx);
            }
            None => {
                let prefs = session::home().map(|home| home.join("prefs.json"));
                AppState::install(prefs, session::store(), cx);
            }
        });
        menus(cx);
        open_window(cx);
        cx.activate(true);
    });
}

fn open_window(cx: &mut App) {
    let kept = app(cx).read(cx).prefs.frame.and_then(|[x, y, w, h]| {
        let bounds = Bounds::new(point(px(x), px(y)), size(px(w), px(h)));
        // Only where a display still is.
        cx.displays()
            .iter()
            .any(|d| d.bounds().contains(&bounds.center()))
            .then_some(bounds)
    });
    let bounds = kept.unwrap_or_else(|| Bounds::centered(None, size(px(1360.), px(860.)), cx));
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(980.), px(640.))),
        titlebar: Some(TitlebarOptions {
            title: Some("SDI".into()),
            appears_transparent: true,
            traffic_light_position: Some(point(px(16.), px(14.))),
        }),
        window_background: WindowBackgroundAppearance::Opaque,
        ..TitleBar::window_options()
    };
    let opened = cx.open_window(options, |window, cx| {
        let shell = cx.new(|cx| Shell::new(window, cx));
        cx.new(|cx| Root::new(shell, window, cx))
    });
    cx.spawn(async move |cx| {
        if let Err(error) = opened.await {
            eprintln!("sdi: the window did not open: {error:#}");
            cx.update(|cx| cx.quit());
        }
    })
    .detach();
}

/// Goes to a page of the sidebar, unless it or one below it is open.
fn show(route: Route, cx: &mut App) {
    let state = app(cx);
    if state.read(cx).workspace().is_some() && state.read(cx).route.menu_entry() != route {
        go(route, cx);
    }
}

fn keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-w", CloseWindow, None),
        KeyBinding::new("cmd-r", Refresh, None),
        KeyBinding::new("cmd-[", GoBack, None),
        KeyBinding::new("cmd-]", GoForward, None),
        KeyBinding::new("cmd-b", ToggleMenu, None),
        KeyBinding::new("ctrl-cmd-f", ToggleFullScreen, None),
        KeyBinding::new("cmd-0", ZoomReset, None),
        KeyBinding::new("cmd--", ZoomOut, None),
        // The last one is what menus show; the others are the same key with and without shift.
        KeyBinding::new("cmd-=", ZoomIn, None),
        KeyBinding::new("cmd-shift-=", ZoomIn, None),
        KeyBinding::new("cmd-+", ZoomIn, None),
        KeyBinding::new("cmd-1", ShowHome, None),
        KeyBinding::new("cmd-2", ShowApprovals, None),
        KeyBinding::new("cmd-3", ShowProposals, None),
        KeyBinding::new("cmd-4", ShowExecutions, None),
        KeyBinding::new("cmd-5", ShowReviews, None),
        KeyBinding::new("cmd-6", ShowKnowledge, None),
        KeyBinding::new("cmd-7", ShowProjects, None),
        KeyBinding::new("cmd-,", ShowSettings, None),
    ]);
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.on_action(|_: &Refresh, cx| app(cx).update(cx, |s, cx| s.refresh(cx)));
    cx.on_action(|_: &GoBack, cx| app(cx).update(cx, |s, cx| s.go_back(cx)));
    cx.on_action(|_: &GoForward, cx| app(cx).update(cx, |s, cx| s.go_forward(cx)));
    cx.on_action(|_: &ToggleMenu, cx| app(cx).update(cx, |s, cx| s.toggle_menu(cx)));
    cx.on_action(|_: &SignOut, cx| app(cx).update(cx, |s, cx| s.sign_out(cx)));
    cx.on_action(|_: &ZoomIn, cx| app(cx).update(cx, |s, cx| s.zoom(Some(true), cx)));
    cx.on_action(|_: &ZoomOut, cx| app(cx).update(cx, |s, cx| s.zoom(Some(false), cx)));
    cx.on_action(|_: &ZoomReset, cx| app(cx).update(cx, |s, cx| s.zoom(None, cx)));
    cx.on_action(|_: &ShowHome, cx| show(Route::Overview, cx));
    cx.on_action(|_: &ShowApprovals, cx| show(Route::Approvals, cx));
    cx.on_action(|_: &ShowProposals, cx| show(Route::Proposals, cx));
    cx.on_action(|_: &ShowExecutions, cx| show(Route::Executions, cx));
    cx.on_action(|_: &ShowReviews, cx| show(Route::Reviews { project: None }, cx));
    cx.on_action(|_: &ShowKnowledge, cx| show(Route::Patterns, cx));
    cx.on_action(|_: &ShowProjects, cx| show(Route::Projects, cx));
    cx.on_action(|_: &ShowSettings, cx| show(Route::Settings, cx));
    // Deferred: a menu command runs while its window is being updated.
    cx.on_action(|_: &CloseWindow, cx| {
        cx.defer(|cx| {
            if let Some(window) = cx.active_window() {
                let _ = window.update(cx, |_, window, _| window.remove_window());
            }
        });
    });
    cx.on_action(|_: &ToggleFullScreen, cx| {
        cx.defer(|cx| {
            if let Some(window) = cx.active_window().or_else(|| cx.windows().first().copied()) {
                let _ = window.update(cx, |_, window, _| window.toggle_fullscreen());
            }
        });
    });
}

fn menus(cx: &mut App) {
    cx.set_menus([
        Menu::new("SDI").items([
            MenuItem::action("Settings…", ShowSettings),
            MenuItem::separator(),
            MenuItem::action("Sign Out", SignOut),
            MenuItem::separator(),
            MenuItem::action("Quit SDI", Quit),
        ]),
        Menu::new("Go").items([
            MenuItem::action("Home", ShowHome),
            MenuItem::action("Approvals", ShowApprovals),
            MenuItem::action("Proposals", ShowProposals),
            MenuItem::action("Executions", ShowExecutions),
            MenuItem::action("Reviews", ShowReviews),
            MenuItem::action("Knowledge", ShowKnowledge),
            MenuItem::action("Projects", ShowProjects),
            MenuItem::separator(),
            MenuItem::action("Search…", search::Open),
            MenuItem::action("Back", GoBack),
            MenuItem::action("Forward", GoForward),
        ]),
        Menu::new("View").items([
            MenuItem::action("Show or Hide Sidebar", ToggleMenu),
            MenuItem::action("Refresh", Refresh),
            MenuItem::separator(),
            MenuItem::action("Zoom In", ZoomIn),
            MenuItem::action("Zoom Out", ZoomOut),
            MenuItem::action("Actual Size", ZoomReset),
            MenuItem::separator(),
            MenuItem::action("Enter Full Screen", ToggleFullScreen),
        ]),
        Menu::new("Window").items([MenuItem::action("Close Window", CloseWindow)]),
    ]);
}
