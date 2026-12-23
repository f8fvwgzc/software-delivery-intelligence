//! Before there is a workspace: which server, and signing in to it.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, relative,
};
use gpui_component::button::ButtonVariants as _;
use gpui_component::input::{InputEvent, InputState};
use gpui_component::spinner::Spinner;
use gpui_component::{Sizable as _, h_flex, v_flex};
use sdi_client::{ApiError, Client};
use sdi_ui::parts::{Field, Tone, button, note, primary, text_input};
use sdi_ui::state::{AppState, Phase};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{app, icons};

/// What a server on this machine is usually at.
const HERE: &str = "http://localhost:8080";

pub struct Welcome {
    state: Entity<AppState>,
    address: Entity<InputState>,
    /// The address is being changed although there is one.
    changing: bool,
    error: Option<SharedString>,
    _subscriptions: Vec<Subscription>,
}

impl Welcome {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let state = app(cx);
        let kept = state.read(cx).prefs.server.clone().unwrap_or_default();
        let address = cx.new(|cx| InputState::new(window, cx).placeholder(HERE).default_value(kept));
        let subscriptions = vec![
            cx.observe(&state, |_, _, cx| cx.notify()),
            cx.subscribe_in(&address, window, |this, _, event: &InputEvent, _, cx| match event {
                InputEvent::PressEnter { .. } => this.connect(cx),
                InputEvent::Change => {
                    this.error = None;
                    cx.notify();
                }
                _ => {}
            }),
        ];
        Self {
            state,
            address,
            changing: false,
            error: None,
            _subscriptions: subscriptions,
        }
    }

    fn connect(&mut self, cx: &mut Context<Self>) {
        let typed = self.address.read(cx).value();
        let typed = if typed.trim().is_empty() { HERE.into() } else { typed };
        match Client::new(&typed) {
            Ok(client) => {
                self.changing = false;
                self.state.update(cx, |state, cx| state.use_server(client, cx));
            }
            Err(error) => self.error = Some(error.to_string().into()),
        }
        cx.notify();
    }

    /// The form with the server's address.
    fn server_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let earlier = self.state.read(cx).prefs.servers.clone();
        let p = palette(cx);
        v_flex()
            .w_full()
            .gap(theme::LG)
            .child(
                Field::new("Server address", text_input(&self.address))
                    .hint("Where the SDI gateway runs. On this machine that is localhost:8080.")
                    .error(self.error.clone()),
            )
            .when(earlier.len() > 1, |s| {
                s.child(
                    h_flex()
                        .flex_wrap()
                        .gap(theme::SM)
                        .children(earlier.into_iter().enumerate().map(|(ix, server)| {
                            let words = SharedString::from(server.clone());
                            div()
                                .id(("earlier", ix))
                                .text_size(theme::CAPTION)
                                .text_color(p.accent)
                                .cursor_pointer()
                                .child(words)
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    let server = server.clone();
                                    this.address.update(cx, |input, cx| input.set_value(server, window, cx));
                                    this.connect(cx);
                                }))
                        })),
                )
            })
            .child(
                primary("connect", "Connect")
                    .w_full()
                    .h(dp(30.))
                    .on_click(cx.listener(|this, _, _, cx| this.connect(cx))),
            )
            .into_any_element()
    }

    fn other_server(&self, cx: &mut Context<Self>) -> AnyElement {
        button("other-server", "Use another server")
            .ghost()
            .on_click(cx.listener(|this, _, _, cx| {
                this.changing = true;
                cx.notify();
            }))
            .into_any_element()
    }

    fn waiting(&self, words: &'static str, cancel: Option<AnyElement>, cx: &Context<Self>) -> AnyElement {
        let p = palette(cx);
        v_flex()
            .w_full()
            .items_center()
            .gap(theme::MD)
            .child(Spinner::new().small().color(p.dim))
            .child(div().text_color(p.dim).child(words))
            .children(cancel)
            .into_any_element()
    }

    fn sign_in(&self, error: Option<ApiError>, cx: &mut Context<Self>) -> AnyElement {
        let state = self.state.clone();
        v_flex()
            .w_full()
            .items_center()
            .gap(theme::MD)
            .children(error.map(|e| note(Tone::Bad, e.to_string(), None, cx)))
            .child(
                primary("sign-in", "Sign in with GitHub")
                    .w_full()
                    .h(dp(30.))
                    .on_click(move |_, _, cx| state.update(cx, |state, cx| state.sign_in(cx))),
            )
            .child(self.other_server(cx))
            .into_any_element()
    }
}

impl Render for Welcome {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let (phase, server) = {
            let state = self.state.read(cx);
            (
                state.phase.clone(),
                SharedString::from(state.client().server().to_owned()),
            )
        };
        let choosing = self.changing || phase == Phase::NoServer;
        let (title, text): (&str, SharedString) = match &phase {
            _ if choosing => (
                "Connect to SDI",
                "This app shows an SDI server: yours, or your team's.".into(),
            ),
            Phase::Unreachable(_) => ("The server does not answer", server.clone()),
            _ => ("Sign in", server.clone()),
        };
        let content = match phase {
            _ if choosing => self.server_form(cx),
            Phase::NoServer => self.server_form(cx),
            Phase::Connecting | Phase::Ready => self.waiting("Connecting…", None, cx),
            Phase::SignedOut(error) => self.sign_in(error, cx),
            Phase::SigningIn => {
                let state = self.state.clone();
                let cancel = button("cancel", "Cancel")
                    .on_click(move |_, _, cx| state.update(cx, |state, cx| state.cancel_sign_in(cx)));
                self.waiting("Finish signing in in your browser", Some(cancel.into_any_element()), cx)
            }
            Phase::Unreachable(error) => {
                let state = self.state.clone();
                v_flex()
                    .w_full()
                    .items_center()
                    .gap(theme::MD)
                    .child(note(Tone::Warn, error.to_string(), None, cx))
                    .child(
                        primary("again", "Try again")
                            .w_full()
                            .h(dp(30.))
                            .on_click(move |_, _, cx| state.update(cx, |state, cx| state.connect(cx))),
                    )
                    .child(self.other_server(cx))
                    .into_any_element()
            }
        };
        h_flex().size_full().justify_center().child(
            v_flex()
                .w(dp(320.))
                .mb(dp(44.))
                .items_center()
                .gap(theme::XL)
                .child(
                    h_flex()
                        .size(dp(40.))
                        .justify_center()
                        .rounded(dp(10.))
                        .bg(p.primary)
                        .text_color(p.on_primary)
                        .child(icons::pipeline().size(dp(20.))),
                )
                .child(
                    v_flex()
                        .w_full()
                        .items_center()
                        .gap(theme::XS)
                        .child(
                            div()
                                .text_size(theme::TITLE)
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(title),
                        )
                        .child(
                            div()
                                .text_center()
                                .line_height(relative(1.5))
                                .text_color(p.dim)
                                .child(text),
                        ),
                )
                .child(content),
        )
    }
}
