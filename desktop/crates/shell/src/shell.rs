//! The window's content.
//!
//! ```text
//! ┌──────────────┬────────────────────────────────────────────────┐
//! │ ● ● ●      ▯ │ ‹ ›  Approvals   Approving resumes the exe…  ▢ │ 42, the page's bar
//! │              ├────────────────────────────────────────────────┤
//! │ ■ acme    ⌄  │                                                │
//! │ ⌂ Home       │  Waiting for a decision  2                     │
//! │ ⎍ Approvals 2│  ────────────────────────────────────────────  │
//! │ …            │  Deploy to staging            Reject  Approve  │
//! │ Projects   + │  ────────────────────────────────────────────  │
//! │ ▪ web        │                                                │
//! ├──────────────┤                                                │
//! │ ● octocat  ⚙ │                                                │
//! └──────────────┴────────────────────────────────────────────────┘
//!    220 (⌘B)       the rest
//! ```

use std::time::Duration;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyView, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, MouseButton, NavigationDirection,
    ParentElement as _, Render, Styled as _, Subscription, Task, Window, div,
};
use gpui_component::{h_flex, v_flex};
use sdi_ui::parts::moves_window;
use sdi_ui::state::{AppState, Phase};
use sdi_ui::theme::{self, palette};
use sdi_ui::{app, people};

use crate::sidebar::Sidebar;
use crate::welcome::Welcome;

/// Times ("5 min ago") are drawn anew this often.
const TICK: Duration = Duration::from_secs(30);

pub struct Shell {
    state: Entity<AppState>,
    sidebar: Option<Entity<Sidebar>>,
    welcome: Entity<Welcome>,
    /// The page that is open and the key it was made for.
    page: Option<(String, AnyView)>,
    /// The workspace everything here belongs to.
    workspace: Option<String>,
    _subscriptions: Vec<Subscription>,
    _tick: Task<()>,
}

impl Shell {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let state = app(cx);
        let names = people::init(cx);
        let subscriptions = vec![
            cx.observe(&state, |_, _, cx| cx.notify()),
            cx.observe(&names, |_, _, cx| cx.notify()),
            cx.observe_window_appearance(window, |_, _, cx| theme::sync(cx)),
            cx.observe_window_bounds(window, |this, window, cx| {
                if !window.is_fullscreen() {
                    let b = window.bounds();
                    let frame = [b.origin.x, b.origin.y, b.size.width, b.size.height].map(f32::from);
                    this.state.update(cx, |s, cx| s.set_frame(frame, cx));
                }
            }),
        ];
        let tick = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    return;
                }
            }
        });
        Self {
            state,
            sidebar: None,
            welcome: cx.new(|cx| Welcome::new(window, cx)),
            page: None,
            workspace: None,
            _subscriptions: subscriptions,
            _tick: tick,
        }
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let (route, hidden, workspace) = {
            let state = self.state.read(cx);
            let workspace = (state.phase == Phase::Ready)
                .then(|| state.client().workspace())
                .flatten();
            (state.route.clone(), state.prefs.menu_hidden, workspace)
        };
        if workspace != self.workspace {
            // Everything shown belonged to the workspace, or the session, before.
            (self.page, self.sidebar) = (None, None);
            self.workspace = workspace.clone();
        }
        let body = if workspace.is_none() {
            v_flex()
                .size_full()
                .child(moves_window(div()).flex_none().w_full().h(theme::BAR))
                .child(div().flex_1().min_h_0().w_full().child(self.welcome.clone()))
                .into_any_element()
        } else {
            let key = route.page_key();
            if self.page.as_ref().is_none_or(|(of, _)| *of != key) {
                self.page = Some((key, crate::open(&route, window, cx)));
            }
            let sidebar = self.sidebar.get_or_insert_with(|| cx.new(Sidebar::new)).clone();
            let page = self.page.as_ref().map(|(_, view)| view.clone());
            h_flex()
                .size_full()
                .items_start()
                .when(!hidden, |s| s.child(sidebar))
                .child(div().flex_1().min_w_0().h_full().children(page))
                .into_any_element()
        };
        let (back, forward) = (self.state.clone(), self.state.clone());
        div()
            .relative()
            .size_full()
            .bg(p.window)
            .text_color(p.ink)
            .text_size(theme::BODY)
            .on_mouse_down(MouseButton::Navigate(NavigationDirection::Back), move |_, _, cx| {
                back.update(cx, |s, cx| s.go_back(cx))
            })
            .on_mouse_down(MouseButton::Navigate(NavigationDirection::Forward), move |_, _, cx| {
                forward.update(cx, |s, cx| s.go_forward(cx))
            })
            .child(body)
    }
}
