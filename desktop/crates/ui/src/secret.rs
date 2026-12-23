//! Storing a secret of the workspace: a value goes in once and never comes back. Everything else holds
//! names only.

use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Subscription, Window, div,
};
use gpui_component::button::ButtonVariants as _;
use gpui_component::input::{InputState, TextareaState};
use gpui_component::{h_flex, v_flex};
use sdi_client::models::{SecretInfo, SetSecretRequest};

use crate::parts::{
    Field, button, close_dialog, dialog_body, does, form, listen, open_dialog, primary, text_area, text_input,
};
use crate::refusal::{Names, Refusal};
use crate::theme::{self, dp, palette};
use crate::{Fetch, Query, Work, Working, app, toast};

pub type Secrets = Entity<Query<Vec<SecretInfo>>>;

/// The names and hints of the workspace's secrets, for admins. No call returns a value.
pub fn secrets(cx: &App) -> Fetch<Vec<SecretInfo>> {
    let workspace = app(cx).read(cx).client().workspace().unwrap_or_default();
    Fetch::new("secrets", move |api| api.list_secrets(&workspace))
}

/// Opens the form: for a new secret, or for another value of one there is. `on_stored` gets its name.
pub fn store(
    secrets: &Secrets,
    old: Option<&SecretInfo>,
    on_stored: impl Fn(SharedString, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let title = old.map_or_else(|| "Store a secret".to_owned(), |old| format!("Replace {}", old.name));
    let view = cx.new(|cx| SecretForm::new(secrets.clone(), old, Box::new(on_stored), window, cx));
    open_dialog(title, dp(440.), view, window, cx);
}

/// What was typed, bent to what the server takes: `jenkins token` is `JENKINS_TOKEN`.
pub fn normal(name: &str) -> String {
    let letter = |c: char| match c {
        ' ' | '-' | '.' | '/' => Some('_'),
        c if c.is_ascii_alphanumeric() || c == '_' => Some(c.to_ascii_uppercase()),
        _ => None,
    };
    name.trim().chars().filter_map(letter).take(64).collect()
}

pub fn is_name(name: &str) -> bool {
    name.len() > 1 && name.starts_with(|c: char| c.is_ascii_uppercase())
}

type OnStored = Box<dyn Fn(SharedString, &mut Window, &mut App)>;

/// The value field: one hidden line, or several for a key file.
enum Value {
    Line(Entity<InputState>),
    Lines(Entity<TextareaState>),
}

struct SecretForm {
    secrets: Secrets,
    on_stored: OnStored,
    /// The name, when it is another value for a secret there is.
    fixed: Option<String>,
    name: Entity<InputState>,
    value: Value,
    about: Entity<InputState>,
    tried: bool,
    refused: Option<Refusal>,
    work: Work,
    _typed: Vec<Subscription>,
}

impl Working for SecretForm {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

fn hidden_line(window: &mut Window, cx: &mut Context<SecretForm>) -> Entity<InputState> {
    cx.new(|cx| InputState::new(window, cx).masked(true))
}

impl SecretForm {
    fn new(
        secrets: Secrets,
        old: Option<&SecretInfo>,
        on_stored: OnStored,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("JENKINS_TOKEN"));
        let about = old.and_then(|old| old.description.clone()).unwrap_or_default();
        let about = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("What uses it, and who can make a new one")
                .default_value(about)
        });
        let value = hidden_line(window, cx);
        let first = if old.is_some() { &value } else { &name };
        first.update(cx, |input, cx| input.focus(window, cx));
        let typed = Self::listen(&[&name, &value, &about], window, cx);
        Self {
            secrets,
            on_stored,
            fixed: old.map(|old| old.name.clone()),
            name,
            value: Value::Line(value),
            about,
            tried: false,
            refused: None,
            work: Work::default(),
            _typed: typed,
        }
    }

    fn listen(fields: &[&Entity<InputState>], window: &Window, cx: &mut Context<Self>) -> Vec<Subscription> {
        listen(fields, |form: &mut Self| &mut form.refused, Self::store, window, cx)
    }

    /// Between one hidden line and several open ones. What was typed is not carried over: a hidden
    /// value must not become readable by a click.
    fn turn(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.value = match self.value {
            Value::Line(_) => Value::Lines(cx.new(|cx| TextareaState::new(window, cx).rows(6))),
            Value::Lines(_) => {
                let line = hidden_line(window, cx);
                self._typed.extend(Self::listen(&[&line], window, cx));
                Value::Line(line)
            }
        };
        cx.notify();
    }

    fn name(&self, cx: &App) -> String {
        self.fixed
            .clone()
            .unwrap_or_else(|| normal(&self.name.read(cx).value()))
    }

    fn typed(&self, cx: &App) -> String {
        match &self.value {
            Value::Line(line) => line.read(cx).value().to_string(),
            Value::Lines(lines) => lines.read(cx).value().to_string(),
        }
    }

    fn store(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tried = true;
        cx.notify();
        let (name, value) = (self.name(cx), self.typed(cx));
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
                this.secrets.update(cx, |query, cx| query.refetch(cx));
                close_dialog(window, cx);
                (this.on_stored)(stored.name.clone().into(), window, cx);
                let words = format!("{} is stored. Its value is not shown again.", stored.name);
                toast::ok(words, window, cx);
            },
            |this, error, _, _| {
                let fields = ["name", "value", "description"].map(Names::of);
                this.refused = Some(Refusal::read(&error, &fields));
            },
            window,
            cx,
        );
    }

    /// What the server has against a field, else what is wrong with it once it was sent.
    fn error(&self, field: &str, wrong: bool, words: &'static str) -> Option<SharedString> {
        Refusal::of(self.refused.as_ref(), field).or((self.tried && wrong).then(|| words.into()))
    }

    fn name_field(&self, cx: &App) -> Option<AnyElement> {
        if self.fixed.is_some() {
            return None;
        }
        let name = self.name(cx);
        let taken = self
            .secrets
            .read(cx)
            .value()
            .is_some_and(|all| all.iter().any(|s| s.name == name));
        let hint = if taken {
            format!("There is a {name} already: storing it replaces the value.")
        } else if name.is_empty() {
            "Letters, digits and underscores, starting with a letter.".into()
        } else {
            format!("Stored as {name}.")
        };
        let bad = self.error("name", !is_name(&name), "Give it a name such as JENKINS_TOKEN.");
        Some(
            Field::new("Name", text_input(&self.name))
                .hint(hint)
                .error(bad)
                .into_any_element(),
        )
    }

    fn value_field(&self, cx: &mut Context<Self>) -> AnyElement {
        let (control, other) = match &self.value {
            Value::Line(line) => (
                text_input(line).mask_toggle().into_any_element(),
                "It has several lines, like a key file",
            ),
            Value::Lines(lines) => (
                text_area(lines).font_family(theme::mono(cx)).into_any_element(),
                "It is one line, hide it",
            ),
        };
        let bad = self.error("value", self.typed(cx).is_empty(), "Enter the value to store.");
        let turn = cx.listener(|this, _, window, cx| this.turn(window, cx));
        let turn = h_flex()
            .text_size(theme::CAPTION)
            .child(does("turn-value", other, turn, cx));
        v_flex()
            .gap(dp(6.))
            .child(Field::new("Value", control).error(bad))
            .child(turn)
            .into_any_element()
    }
}

impl Render for SecretForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut fields: Vec<AnyElement> = Refusal::whole(self.refused.as_ref(), cx).into_iter().collect();
        fields.push(
            div()
                .text_color(palette(cx).dim)
                .child("Encrypted for this workspace. Nobody can read the value again, here or through the API.")
                .into_any_element(),
        );
        fields.extend(self.name_field(cx));
        fields.push(self.value_field(cx));
        fields.push(
            Field::new("What it is for", text_input(&self.about))
                .optional()
                .error(self.error("description", false, ""))
                .into_any_element(),
        );
        dialog_body(
            form(fields),
            [
                button("secret-cancel", "Cancel")
                    .ghost()
                    .on_click(|_, window, cx| close_dialog(window, cx))
                    .into_any_element(),
                primary("secret-store", if self.fixed.is_some() { "Replace" } else { "Store" })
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
        assert_eq!(normal("a.b/c€"), "A_B_C");
        assert!(is_name("JENKINS_TOKEN"));
        assert!(!is_name("_TOKEN") && !is_name("7X") && !is_name("A") && !is_name(""));
    }
}
