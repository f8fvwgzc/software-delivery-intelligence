//! Stores a kubeconfig as a secret of the workspace. It holds the keys of a cluster, so it is taken
//! from the clipboard or a file and sent: it is never drawn, not even while it is stored.

use std::rc::Rc;

use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, PathPromptOptions, Render,
    SharedString, Styled as _, Subscription, Window, div,
};
use gpui_component::button::ButtonVariants as _;
use gpui_component::input::{InputEvent, InputState};
use gpui_component::{h_flex, v_flex};
use sdi_client::models::{SecretInfo, SetSecretRequest};
use sdi_ui::parts::{Field, Off as _, button, close_dialog, dialog_body, form, open_dialog, primary, text_input};
use sdi_ui::refusal::{Names, Refusal};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{Query, Work, Working, app, toast, words};

use crate::application::paragraph;

const FIELDS: &[(&str, &[&str])] = &[("name", &["name"]), ("value", &["value"])];
/// What the server takes in one secret.
const MOST: usize = 32 * 1024;

type OnStored = Rc<dyn Fn(&str, &mut App)>;

pub fn open(
    name: String,
    secrets: Entity<Query<Vec<SecretInfo>>>,
    on_stored: OnStored,
    window: &mut Window,
    cx: &mut App,
) {
    let view = cx.new(|cx| StoreKubeconfig::new(name, secrets, on_stored, window, cx));
    open_dialog("Store a kubeconfig", dp(440.), view, window, cx);
}

/// What a secret may be called: `STAGING_KUBECONFIG`.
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

/// The name to suggest: the one a cluster has, else one after the cluster.
pub fn secret_name(chosen: &str, cluster: &str) -> String {
    if !chosen.is_empty() {
        return chosen.to_owned();
    }
    match normal(cluster) {
        cluster if cluster.is_empty() => "KUBECONFIG".into(),
        cluster => format!("{cluster}_KUBECONFIG"),
    }
}

/// Text that looks like a kubeconfig, or why it is not taken. The reason never quotes it.
fn check(text: &str) -> Result<(), String> {
    if text.trim().is_empty() {
        return Err("There is no text in it.".into());
    }
    if text.len() > MOST {
        return Err(format!(
            "It has {}. A secret holds at most {}: leave out the clusters SDI does not need.",
            words::bytes(text.len() as i64),
            words::bytes(MOST as i64)
        ));
    }
    if !(text.contains("clusters") && text.contains("server")) {
        return Err("This is no kubeconfig: it lists no clusters.".into());
    }
    Ok(())
}

struct StoreKubeconfig {
    secrets: Entity<Query<Vec<SecretInfo>>>,
    on_stored: OnStored,
    name: Entity<InputState>,
    /// The kubeconfig, and where it came from. Nothing here writes it anywhere but to the server.
    content: Option<(String, SharedString)>,
    wrong: Option<SharedString>,
    tried: bool,
    refused: Option<Refusal>,
    work: Work,
    _subscriptions: Vec<Subscription>,
}

impl Working for StoreKubeconfig {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

impl StoreKubeconfig {
    fn new(
        name: String,
        secrets: Entity<Query<Vec<SecretInfo>>>,
        on_stored: OnStored,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx).default_value(name));
        let subscriptions = vec![
            cx.observe(&secrets, |_, _, cx| cx.notify()),
            cx.subscribe(&name, |this: &mut Self, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.refused = None;
                    cx.notify();
                }
            }),
        ];
        Self {
            secrets,
            on_stored,
            name,
            content: None,
            wrong: None,
            tried: false,
            refused: None,
            work: Work::default(),
            _subscriptions: subscriptions,
        }
    }

    fn take(&mut self, text: String, from: SharedString, cx: &mut Context<Self>) {
        self.refused = None;
        match check(&text) {
            Ok(()) => {
                self.content = Some((text, from));
                self.wrong = None;
            }
            Err(why) => {
                self.content = None;
                self.wrong = Some(why.into());
            }
        }
        cx.notify();
    }

    fn paste(&mut self, cx: &mut Context<Self>) {
        let text = cx.read_from_clipboard().and_then(|item| item.text());
        self.take(text.unwrap_or_default(), "the clipboard".into(), cx);
    }

    fn choose_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Choose".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = chosen.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            let read = cx
                .background_spawn(async move {
                    // A wrong pick may be a film: its size is looked at before it is read.
                    let size = std::fs::metadata(&path)?.len();
                    if size > 1024 * 1024 {
                        return Err(std::io::Error::other("the file is too large"));
                    }
                    std::fs::read_to_string(&path)
                })
                .await;
            this.update(cx, |this, cx| match read {
                Ok(text) => this.take(text, name.into(), cx),
                Err(error) => {
                    this.content = None;
                    this.wrong = Some(format!("{name} cannot be read: {error}.").into());
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn store(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tried = true;
        cx.notify();
        let name = normal(&self.name.read(cx).value());
        let Some((value, _)) = self.content.clone().filter(|_| is_name(&name)) else {
            return;
        };
        let body = SetSecretRequest {
            value,
            description: Some("Kubeconfig of a cluster".into()),
        };
        let workspace = app(cx).read(cx).client().workspace().unwrap_or_default();
        self.act_or(
            "store",
            move |api| api.set_secret(&workspace, &name, &body),
            |this, stored: SecretInfo, window, cx| {
                this.content = None;
                this.secrets.update(cx, |secrets, cx| secrets.refetch(cx));
                (this.on_stored)(&stored.name, cx);
                close_dialog(window, cx);
                toast::ok(format!("{} is stored. It is not shown again.", stored.name), window, cx);
            },
            |this, error, _, _| this.refused = Some(Refusal::read(&error, &Names::table(FIELDS))),
            window,
            cx,
        );
    }

    fn content_field(&self, cx: &mut Context<Self>) -> AnyElement {
        let ways = h_flex()
            .w_full()
            .flex_wrap()
            .gap(theme::SM)
            .child(button("paste", "Paste from the clipboard").on_click(cx.listener(|this, _, _, cx| this.paste(cx))))
            .child(
                button("file", "Choose a file…")
                    .on_click(cx.listener(|this, _, window, cx| this.choose_file(window, cx))),
            );
        let have = self.content.as_ref().map(|(text, from)| {
            let size = words::bytes(text.len() as i64);
            div()
                .text_size(theme::BODY)
                .text_color(palette(cx).dim)
                .child(format!("{size} from {from}. It is not shown here."))
        });
        let error = Refusal::of(self.refused.as_ref(), "value")
            .or_else(|| self.wrong.clone())
            .or_else(|| {
                let missing = self.tried && self.content.is_none();
                missing.then(|| "Paste it or choose its file.".into())
            });
        Field::new(
            "Kubeconfig",
            v_flex().w_full().gap(theme::SM).child(ways).children(have),
        )
        .error(error)
        .into_any_element()
    }
}

impl Render for StoreKubeconfig {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let name = normal(&self.name.read(cx).value());
        let stored = self.secrets.read(cx).value();
        let taken = stored.is_some_and(|all| all.iter().any(|s| s.name == name));
        let hint = if taken {
            format!("{name} exists: this replaces what is in it, for everything that uses it.")
        } else if name.is_empty() {
            "Letters, digits and underscores, starting with a letter.".into()
        } else {
            format!("Stored as {name}.")
        };
        let bad_name = (self.tried && !is_name(&name)).then(|| "Give it a name such as STAGING_KUBECONFIG.".into());
        let mut fields: Vec<AnyElement> = Refusal::whole(self.refused.as_ref(), cx).into_iter().collect();
        fields.push(paragraph(
            "Encrypted for this workspace. Nobody can read it again, here or through the API. Use an account made for \
             SDI: commands that run on your own computer to sign in do not work on the server.",
            cx,
        ));
        fields.push(self.content_field(cx));
        fields.push(
            Field::new("Name of the secret", text_input(&self.name))
                .hint(hint)
                .error(Refusal::of(self.refused.as_ref(), "name").or(bad_name))
                .into_any_element(),
        );
        dialog_body(
            form(fields),
            [
                button("cancel-secret", "Cancel")
                    .ghost()
                    .on_click(|_, window, cx| close_dialog(window, cx))
                    .into_any_element(),
                primary("store-secret", if taken { "Replace" } else { "Store" })
                    .loading(self.work.is("store"))
                    .on_click(cx.listener(|this, _, window, cx| this.store(window, cx)))
                    .off(None),
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_follows_the_cluster() {
        assert_eq!(secret_name("", "eu-staging"), "EU_STAGING_KUBECONFIG");
        assert_eq!(secret_name("", " "), "KUBECONFIG");
        assert_eq!(secret_name("PROD_KUBECONFIG", "x"), "PROD_KUBECONFIG");
        assert!(is_name("EU_STAGING_KUBECONFIG") && !is_name("7_KUBECONFIG"));
    }

    #[test]
    fn only_a_kubeconfig_is_taken_and_a_reason_never_quotes_it() {
        assert!(check("apiVersion: v1\nclusters:\n- cluster:\n    server: https://k8s.test\n").is_ok());
        assert!(check(" \n").is_err());
        let wrong = check("token: hunter2").unwrap_err();
        assert!(!wrong.contains("hunter2"));
        assert!(check(&format!("clusters server {}", "x".repeat(MOST))).is_err());
    }
}
