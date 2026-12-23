//! What is asked for when the model or its key changes.

use gpui::{AnyElement, AppContext as _, Context, Entity, IntoElement, Render, SharedString, Subscription, Window};
use gpui_component::button::ButtonVariants as _;
use gpui_component::input::InputState;
use sdi_client::models::{
    DataControls, IntelligenceSettings, IntelligenceSettingsPatch, SetReasonerKeyRequest, Settings,
};
use sdi_ui::parts::{Field, Pick, button, choice, close_dialog, dialog_body, form, listen, primary, text_input};
use sdi_ui::{Query, Work, Working, toast};

use super::intelligence;
use super::model::{PROVIDERS, label};
use crate::rows::refused;
use crate::workspace;

/// Provider, address and name of the model. They belong together, so they change together.
pub(super) struct ModelForm {
    settings: Entity<Query<Settings>>,
    provider: SharedString,
    address: Entity<InputState>,
    name: Entity<InputState>,
    tried: bool,
    refused: Option<SharedString>,
    work: Work,
    _typed: Vec<Subscription>,
}

impl Working for ModelForm {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

/// What is wrong with the address of a compatible server.
fn address_error(provider: &str, address: &str) -> Option<&'static str> {
    if provider == "anthropic" {
        return None;
    }
    let rest = address
        .strip_prefix("https://")
        .or_else(|| address.strip_prefix("http://"));
    match rest {
        Some(rest) if !rest.is_empty() && !rest.contains(char::is_whitespace) => None,
        _ => Some("Enter the address, starting with https:// or http://."),
    }
}

impl ModelForm {
    pub(super) fn new(
        current: IntelligenceSettings,
        settings: Entity<Query<Settings>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let address = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("https://api.openai.com/v1")
                .default_value(current.reasoner_base_url.clone())
        });
        let name = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("The name the provider uses")
                .default_value(current.reasoner_model.clone())
        });
        let typed = listen(&[&address, &name], |form| &mut form.refused, Self::save, window, cx);
        Self {
            settings,
            provider: current.reasoner_provider.into(),
            address,
            name,
            tried: false,
            refused: None,
            work: Work::default(),
            _typed: typed,
        }
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tried = true;
        cx.notify();
        let name = self.name.read(cx).value().trim().to_owned();
        let address = self.address.read(cx).value().trim().to_owned();
        if name.is_empty() || address_error(&self.provider, &address).is_some() {
            return;
        }
        let body = intelligence(IntelligenceSettingsPatch {
            reasoner_provider: Some(self.provider.to_string()),
            reasoner_model: Some(name),
            // Only a compatible server has an address of its own.
            reasoner_base_url: (self.provider != "anthropic").then_some(address),
            ..Default::default()
        });
        self.act_or(
            "save",
            move |api| api.update_settings(&body),
            |this, settings, window, cx| {
                this.settings.update(cx, |query, cx| query.put(settings, cx));
                close_dialog(window, cx);
            },
            |this, error, _, _| this.refused = Some(error.to_string().into()),
            window,
            cx,
        );
    }
}

impl Render for ModelForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let picks = PROVIDERS
            .iter()
            .map(|(word, label)| {
                let view = view.clone();
                Pick::new(*label, move |_, cx| {
                    view.update(cx, |this, cx| {
                        this.provider = (*word).into();
                        cx.notify();
                    });
                })
                .chosen(self.provider == *word)
            })
            .collect();
        let address = self.address.read(cx).value();
        let bad_address = address_error(&self.provider, address.trim()).filter(|_| self.tried);
        let bad_name = (self.tried && self.name.read(cx).value().trim().is_empty())
            .then_some("Enter the name the provider expects.");
        let mut fields: Vec<AnyElement> = refused(&self.refused, cx).into_iter().collect();
        fields.push(
            Field::new(
                "Provider",
                choice("provider", label(&PROVIDERS, &self.provider), picks, false),
            )
            .into_any_element(),
        );
        if self.provider != "anthropic" {
            fields.push(
                Field::new("Address", text_input(&self.address))
                    .hint(
                        "Up to /v1. OpenAI, Azure (https://<resource>.openai.azure.com/openai/v1), \
                         OpenRouter (https://openrouter.ai/api/v1) and Ollama (http://ollama:11434/v1) work.",
                    )
                    .error(bad_address)
                    .into_any_element(),
            );
        }
        fields.push(
            Field::new("Model", text_input(&self.name))
                .hint("Sent to the provider as it stands here.")
                .error(bad_name)
                .into_any_element(),
        );
        dialog_body(
            form(fields),
            [
                button("model-cancel", "Cancel")
                    .ghost()
                    .on_click(|_, window, cx| close_dialog(window, cx))
                    .into_any_element(),
                primary("model-save", "Save")
                    .loading(self.work.is("save"))
                    .on_click(cx.listener(|this, _, window, cx| this.save(window, cx)))
                    .into_any_element(),
            ],
        )
    }
}

/// Takes the key once. It is stored encrypted and never shown again.
pub(super) struct KeyForm {
    controls: Entity<Query<DataControls>>,
    settings: Entity<Query<Settings>>,
    key: Entity<InputState>,
    error: Option<SharedString>,
    work: Work,
    _typed: Vec<Subscription>,
}

impl Working for KeyForm {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

impl KeyForm {
    pub(super) fn new(
        controls: Entity<Query<DataControls>>,
        settings: Entity<Query<Settings>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let key = cx.new(|cx| InputState::new(window, cx).masked(true));
        key.update(cx, |key, cx| key.focus(window, cx));
        let typed = listen(&[&key], |form| &mut form.error, Self::save, window, cx);
        Self {
            controls,
            settings,
            key,
            error: None,
            work: Work::default(),
            _typed: typed,
        }
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let key = self.key.read(cx).value().trim().to_owned();
        if key.is_empty() {
            self.error = Some("Paste the key first.".into());
            return cx.notify();
        }
        self.error = None;
        let (workspace, body) = (workspace(cx), SetReasonerKeyRequest { api_key: key });
        self.act_or(
            "save",
            move |api| api.set_reasoner_key(&workspace, &body),
            |this, controls, window, cx| {
                this.controls.update(cx, |query, cx| query.put(controls, cx));
                this.settings.update(cx, |query, cx| query.refetch(cx));
                close_dialog(window, cx);
                toast::ok("The key is stored. It is not shown again.", window, cx);
            },
            |this, error, _, _| this.error = Some(error.to_string().into()),
            window,
            cx,
        );
    }
}

impl Render for KeyForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let field = Field::new("API key", text_input(&self.key).mask_toggle())
            .hint("Encrypted for this workspace. Nobody can read it again, only replace it.")
            .error(self.error.clone());
        dialog_body(
            field,
            [
                button("key-cancel", "Cancel")
                    .ghost()
                    .on_click(|_, window, cx| close_dialog(window, cx))
                    .into_any_element(),
                primary("key-save", "Store")
                    .loading(self.work.is("save"))
                    .on_click(cx.listener(|this, _, window, cx| this.save(window, cx)))
                    .into_any_element(),
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_compatible_server_needs_an_address() {
        assert_eq!(address_error("anthropic", ""), None);
        assert_eq!(address_error("openai_compatible", "http://ollama:11434/v1"), None);
        assert!(address_error("openai_compatible", "ollama:11434").is_some());
        assert!(address_error("openai_compatible", "https://").is_some());
    }
}
