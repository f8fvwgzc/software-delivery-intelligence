//! Naming a workspace secret in a form. A value is typed once, into the dialog that stores it, and
//! never comes back: forms hold names only.

use std::rc::Rc;

use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString, Styled,
    Subscription, Window, div,
};
use gpui_component::button::ButtonVariants as _;
use gpui_component::input::{InputEvent, InputState};
use sdi_client::models::{Role, SecretInfo, SetSecretRequest};
use sdi_ui::parts::{
    Field, Pick, Tone, button, choice, close_dialog, dialog_body, form, note, open_dialog, primary, text_input,
};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{Query, Work, Working, app, needs, toast};

use crate::refusal::{Names, Refusal};

type OnStored = Rc<dyn Fn(SharedString, &mut Window, &mut App)>;

/// The control of a field that names a secret: those there are, and a way to store a new one.
pub fn secret_choice<V: 'static>(
    id: &'static str,
    chosen: &str,
    optional: bool,
    secrets: &Entity<Query<Vec<SecretInfo>>>,
    on_pick: impl Fn(&mut V, SharedString, &mut Context<V>) + 'static,
    cx: &Context<V>,
) -> AnyElement {
    let view = cx.entity();
    let set: OnStored = Rc::new(move |name, _, cx| view.update(cx, |view, cx| on_pick(view, name, cx)));
    let names: Vec<SharedString> = secrets
        .read(cx)
        .value()
        .into_iter()
        .flat_map(|all| all.iter().map(|s| s.name.clone().into()))
        .collect();
    let mut picks = Vec::new();
    if optional {
        let set = set.clone();
        picks.push(Pick::new("None", move |window, cx| set("".into(), window, cx)).chosen(chosen.is_empty()));
    }
    // A name that is not stored, or that may not be read, stays what it is.
    if !chosen.is_empty() && !names.iter().any(|name| name == chosen) {
        picks.push(Pick::new(chosen.to_owned(), |_, _| ()).chosen(true));
    }
    picks.extend(names.iter().map(|name| {
        let (set, picked) = (set.clone(), name.clone());
        Pick::new(name.clone(), move |window, cx| set(picked.clone(), window, cx)).chosen(name == chosen)
    }));
    let secrets = secrets.clone();
    let store = Pick::new("Store a new secret…", move |window, cx| {
        let (secrets, set) = (secrets.clone(), set.clone());
        let view = cx.new(|cx| NewSecret::new(secrets, set, window, cx));
        open_dialog("New secret", dp(420.), view, window, cx);
    });
    picks.push(store.off(needs(Role::Admin, cx)));
    let words = if chosen.is_empty() {
        "Choose a secret".to_owned()
    } else {
        chosen.to_owned()
    };
    choice(id, words, picks, false)
}

/// What a secret may be called: `JENKINS_TOKEN`.
fn normal(name: &str) -> String {
    let word = |c: char| match c {
        ' ' | '-' | '.' => Some('_'),
        c if c.is_ascii_alphanumeric() || c == '_' => Some(c.to_ascii_uppercase()),
        _ => None,
    };
    name.trim().chars().filter_map(word).take(64).collect()
}

fn is_name(name: &str) -> bool {
    name.len() > 1 && name.starts_with(|c: char| c.is_ascii_uppercase())
}

struct NewSecret {
    secrets: Entity<Query<Vec<SecretInfo>>>,
    on_stored: OnStored,
    name: Entity<InputState>,
    value: Entity<InputState>,
    about: Entity<InputState>,
    tried: bool,
    refused: Option<Refusal>,
    work: Work,
    _subscriptions: Vec<Subscription>,
}

impl Working for NewSecret {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

impl NewSecret {
    fn new(
        secrets: Entity<Query<Vec<SecretInfo>>>,
        on_stored: OnStored,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("JENKINS_TOKEN"));
        let value = cx.new(|cx| InputState::new(window, cx).masked(true));
        let about = cx.new(|cx| InputState::new(window, cx).placeholder("What uses it, and who can rotate it"));
        name.update(cx, |name, cx| name.focus(window, cx));
        let subscriptions = [&name, &value, &about]
            .map(|input| {
                cx.subscribe(input, |this: &mut Self, _, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Change) {
                        this.refused = None;
                        cx.notify();
                    }
                })
            })
            .into();
        Self {
            secrets,
            on_stored,
            name,
            value,
            about,
            tried: false,
            refused: None,
            work: Work::default(),
            _subscriptions: subscriptions,
        }
    }

    fn store(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tried = true;
        let name = normal(&self.name.read(cx).value());
        let value = self.value.read(cx).value().to_string();
        cx.notify();
        if !is_name(&name) || value.is_empty() {
            return;
        }
        let about = self.about.read(cx).value().trim().to_owned();
        let body = SetSecretRequest {
            value,
            description: Some(about).filter(|about| !about.is_empty()),
        };
        let workspace = app(cx).read(cx).client().workspace().unwrap_or_default();
        self.act_or(
            "store",
            move |api| api.set_secret(&workspace, &name, &body),
            |this, stored: SecretInfo, window, cx| {
                this.secrets.update(cx, |secrets, cx| secrets.refetch(cx));
                close_dialog(window, cx);
                (this.on_stored)(stored.name.clone().into(), window, cx);
                toast::ok(
                    format!("{} is stored. Its value is not shown again.", stored.name),
                    window,
                    cx,
                );
            },
            |this, error, _, _| {
                let fields = ["name", "value", "description"].map(Names::of);
                this.refused = Some(Refusal::read(&error, &fields));
            },
            window,
            cx,
        );
    }

    fn error(&self, field: &str, own: Option<&str>) -> Option<SharedString> {
        let refused = self.refused.as_ref().filter(|r| r.field.as_deref() == Some(field));
        refused
            .map(|r| r.message.clone())
            .or_else(|| own.filter(|_| self.tried).map(|own| own.to_owned().into()))
    }
}

impl Render for NewSecret {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let name = normal(&self.name.read(cx).value());
        let taken = self
            .secrets
            .read(cx)
            .value()
            .is_some_and(|all| all.iter().any(|s| s.name == name));
        let hint = if taken {
            format!("{name} exists already: storing it replaces its value.")
        } else if name.is_empty() {
            "Letters, digits and underscores, starting with a letter.".into()
        } else {
            format!("Stored as {name}.")
        };
        let bad_name = (!is_name(&name)).then_some("Give it a name such as JENKINS_TOKEN.");
        let bad_value = self
            .value
            .read(cx)
            .value()
            .is_empty()
            .then_some("Enter the value to store.");
        let whole = self.refused.as_ref().filter(|r| r.field.is_none());
        let mut fields = Vec::new();
        if let Some(refusal) = whole {
            fields.push(note(Tone::Bad, refusal.message.clone(), None, cx));
        }
        fields.push(
            div()
                .text_color(palette(cx).dim)
                .text_size(theme::BODY)
                .child("Encrypted for this workspace. Nobody can read the value again, here or through the API.")
                .into_any_element(),
        );
        fields.push(
            Field::new("Name", text_input(&self.name))
                .hint(hint)
                .error(self.error("name", bad_name))
                .into_any_element(),
        );
        fields.push(
            Field::new("Value", text_input(&self.value).mask_toggle())
                .error(self.error("value", bad_value))
                .into_any_element(),
        );
        fields.push(
            Field::new("What it is for", text_input(&self.about))
                .optional()
                .error(self.error("description", None))
                .into_any_element(),
        );
        dialog_body(
            form(fields),
            [
                button("cancel-secret", "Cancel")
                    .ghost()
                    .on_click(|_, window, cx| close_dialog(window, cx))
                    .into_any_element(),
                primary("store-secret", "Store")
                    .loading(self.work.is("store"))
                    .on_click(cx.listener(|this, _, window, cx| this.store(window, cx)))
                    .into_any_element(),
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_becomes_what_the_server_takes() {
        assert_eq!(normal(" jenkins-token "), "JENKINS_TOKEN");
        assert_eq!(normal("a.b c€"), "A_B_C");
        assert!(is_name("JENKINS_TOKEN"));
        assert!(!is_name("_TOKEN") && !is_name("7") && !is_name("A") && !is_name(""));
    }
}
