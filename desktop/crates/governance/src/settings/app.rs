//! This app: how it looks, which server it shows, and who is signed in. Kept on this machine only.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
};
use gpui_component::button::ButtonVariants as _;
use gpui_component::input::InputState;
use gpui_component::{Disableable as _, h_flex, v_flex};
use sdi_client::Client;
use sdi_ui::parts::{
    Field, Frame, button, close_dialog, dialog_body, ghost, icon_button, listen, open_dialog, primary, segmented,
    text_input,
};
use sdi_ui::theme::{self, Appearance, ZOOMS, dp, palette};
use sdi_ui::{app, icons, words};

use super::SettingsView;
use crate::rows::Setting;

const LOOKS: [(Appearance, &str); 3] = [
    (Appearance::System, "System"),
    (Appearance::Light, "Light"),
    (Appearance::Dark, "Dark"),
];

/// Whether there is a smaller and a larger size than this one.
fn room(zoom: f32) -> (bool, bool) {
    let near = |step: &f32| (step - zoom).abs() > 0.001;
    (
        ZOOMS.iter().any(|step| *step < zoom && near(step)),
        ZOOMS.iter().any(|step| *step > zoom && near(step)),
    )
}

impl SettingsView {
    pub(super) fn this_app(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let state = app(cx);
        let look = theme::appearance(cx);
        let chosen = LOOKS.iter().position(|(one, _)| *one == look).unwrap_or_default();
        let looks = segmented("appearance", LOOKS.map(|(_, label)| label), chosen, {
            let state = state.clone();
            move |ix, _, cx| {
                if let Some((look, _)) = LOOKS.get(ix) {
                    state.update(cx, |state, cx| state.set_appearance(*look, cx));
                }
            }
        });
        let read = state.read(cx);
        let server = SharedString::from(read.client().server().to_owned());
        let me = read.me.as_ref().map(|me| {
            let name = me.user.name.trim();
            if name.is_empty() || name == me.user.login {
                me.user.login.clone()
            } else {
                format!("{name}, {} on GitHub", me.user.login)
            }
        });
        let sign_out = {
            let state = state.clone();
            button("sign-out", "Sign out").on_click(move |_, _, cx| state.update(cx, |state, cx| state.sign_out(cx)))
        };
        vec![
            Frame::new("")
                .flush()
                .child(
                    Setting::new("Appearance")
                        .text("System follows the setting of this Mac.")
                        .control(looks),
                )
                .child(
                    Setting::new("Size")
                        .text("Of everything in the window. ⌘+ and ⌘− do the same.")
                        .control(sizes(cx)),
                )
                .into_any_element(),
            Frame::new("Connection")
                .flush()
                .child(
                    Setting::new("Server")
                        .text(server)
                        .control(button("server", "Change…").on_click(|_, window, cx| {
                            open_dialog("Use another server", dp(420.), other(window, cx), window, cx)
                        })),
                )
                .child(
                    Setting::new("Signed in")
                        .text(me.unwrap_or_else(|| "Nobody".into()))
                        .control(sign_out),
                )
                .into_any_element(),
        ]
    }
}

/// Smaller, the size it is, larger. The size itself goes back to the usual one.
fn sizes(cx: &App) -> AnyElement {
    let zoom = theme::zoom(cx);
    let (smaller, larger) = room(zoom);
    let step = |up: Option<bool>| {
        let state = app(cx);
        move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| state.update(cx, |state, cx| state.zoom(up, cx))
    };
    h_flex()
        .gap(theme::XS)
        .child(
            icon_button("smaller", icons::minus(), "Smaller")
                .disabled(!smaller)
                .on_click(step(Some(false))),
        )
        .child(
            ghost("usual-size", words::percent(f64::from(zoom)))
                .w(dp(56.))
                .when(zoom != 1., |s| s.tooltip("Back to 100%"))
                .on_click(step(None)),
        )
        .child(
            icon_button("larger", icons::add(), "Larger")
                .disabled(!larger)
                .on_click(step(Some(true))),
        )
        .into_any_element()
}

/// Asks for the address of another server.
struct Server {
    address: Entity<InputState>,
    error: Option<SharedString>,
    _typed: Vec<Subscription>,
}

fn other(window: &mut Window, cx: &mut App) -> Entity<Server> {
    cx.new(|cx| {
        let address = cx.new(|cx| InputState::new(window, cx).placeholder("sdi.example.com"));
        address.update(cx, |input, cx| input.focus(window, cx));
        let typed = listen(
            &[&address],
            |form: &mut Server| &mut form.error,
            Server::connect,
            window,
            cx,
        );
        Server {
            address,
            error: None,
            _typed: typed,
        }
    })
}

impl Server {
    fn connect(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match Client::new(self.address.read(cx).value().trim()) {
            Ok(client) => {
                close_dialog(window, cx);
                app(cx).update(cx, |state, cx| state.use_server(client, cx));
            }
            Err(error) => {
                self.error = Some(error.to_string().into());
                cx.notify();
            }
        }
    }
}

impl Render for Server {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let state = app(cx).read(cx);
        let here = state.client().server().to_owned();
        let earlier: Vec<String> = state.prefs.servers.iter().filter(|s| **s != here).cloned().collect();
        let known = (!earlier.is_empty()).then(|| {
            h_flex()
                .flex_wrap()
                .gap(theme::MD)
                .text_size(theme::CAPTION)
                .child(div().text_color(p.dim).child("Used before"))
                .children(earlier.into_iter().enumerate().map(|(ix, server)| {
                    div()
                        .id(("earlier", ix))
                        .text_color(p.accent)
                        .cursor_pointer()
                        .child(SharedString::from(server.clone()))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            let server = server.clone();
                            this.address.update(cx, |input, cx| input.set_value(server, window, cx));
                            this.connect(window, cx);
                        }))
                }))
        });
        let content = v_flex()
            .gap(theme::LG)
            .child(
                Field::new("Server address", text_input(&self.address))
                    .hint("What is open here closes, and you sign in there.")
                    .error(self.error.clone()),
            )
            .children(known);
        dialog_body(
            content,
            [
                button("server-cancel", "Cancel")
                    .ghost()
                    .on_click(|_, window, cx| close_dialog(window, cx))
                    .into_any_element(),
                primary("server-connect", "Connect")
                    .on_click(cx.listener(|this, _, window, cx| this.connect(window, cx)))
                    .into_any_element(),
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ends_of_the_sizes_have_no_next_one() {
        assert_eq!(room(1.), (true, true));
        assert_eq!(room(ZOOMS[0]), (false, true));
        assert_eq!(room(ZOOMS[ZOOMS.len() - 1]), (true, false));
    }
}
