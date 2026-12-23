//! Names the image of one commit, so that it can be promoted.

use gpui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString, Styled as _,
    Subscription, Window, div,
};
use gpui_component::button::ButtonVariants as _;
use gpui_component::input::{InputEvent, InputState};
use sdi_client::models::{CreateReleaseRequest, Release};
use sdi_ui::parts::{Field, Tone, button, close_dialog, dialog_body, form, note, open_dialog, primary, text_input};
use sdi_ui::theme::{dp, palette};
use sdi_ui::{Family, Work, Working, toast, touch};

use crate::refusal::{Names, Refusal};

pub fn open(project: &SharedString, window: &mut Window, cx: &mut App) {
    let project = project.clone();
    let view = cx.new(|cx| NewRelease::new(project, window, cx));
    open_dialog("New release", dp(420.), view, window, cx);
}

struct NewRelease {
    project: SharedString,
    commit: Entity<InputState>,
    version: Entity<InputState>,
    tried: bool,
    refused: Option<Refusal>,
    work: Work,
    _subscriptions: Vec<Subscription>,
}

impl Working for NewRelease {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

fn is_commit(text: &str) -> bool {
    (7..=40).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_hexdigit())
}

impl NewRelease {
    fn new(project: SharedString, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let commit = cx.new(|cx| InputState::new(window, cx).placeholder("The newest on the default branch"));
        let version = cx.new(|cx| InputState::new(window, cx).placeholder("v1.4.2"));
        commit.update(cx, |commit, cx| commit.focus(window, cx));
        let subscriptions = [&commit, &version]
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
            project,
            commit,
            version,
            tried: false,
            refused: None,
            work: Work::default(),
            _subscriptions: subscriptions,
        }
    }

    /// The commit as typed, or what is wrong with it.
    fn commit(&self, cx: &App) -> Result<Option<String>, SharedString> {
        let text = self.commit.read(cx).value().trim().to_owned();
        match text.is_empty() {
            true => Ok(None),
            false if is_commit(&text) => Ok(Some(text)),
            false => Err("A commit is 7 to 40 letters of 0–9 and a–f.".into()),
        }
    }

    fn create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tried = true;
        cx.notify();
        let Ok(commit_sha) = self.commit(cx) else { return };
        let version = self.version.read(cx).value().trim().to_owned();
        let body = CreateReleaseRequest {
            commit_sha,
            version: Some(version).filter(|v| !v.is_empty()),
            ..Default::default()
        };
        let project = self.project.clone();
        self.act_or(
            "create",
            move |api| api.create_release(&project, &body),
            |_, release: Release, window, cx| {
                touch([Family::Pipeline], cx);
                close_dialog(window, cx);
                toast::ok(
                    format!("{} can go to the first environment now", release.version),
                    window,
                    cx,
                );
            },
            |this, error, _, _| {
                let fields = [Names::of("commitSha").or("commit").or("sha"), Names::of("version")];
                this.refused = Some(Refusal::read(&error, &fields));
            },
            window,
            cx,
        );
    }

    fn refusal(&self, field: Option<&str>) -> Option<SharedString> {
        let refused = self.refused.as_ref().filter(|r| r.field.as_deref() == field);
        refused.map(|r| r.message.clone())
    }
}

impl Render for NewRelease {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let bad_commit = self.commit(cx).err().filter(|_| self.tried);
        let mut fields = Vec::new();
        if let Some(message) = self.refusal(None) {
            fields.push(note(Tone::Bad, message, None, cx));
        }
        fields.push(
            div()
                .text_color(palette(cx).dim)
                .child("A release is the image that was built from one commit. Builds of the default branch make one by themselves.")
                .into_any_element(),
        );
        fields.push(
            Field::new("Commit", text_input(&self.commit))
                .optional()
                .error(self.refusal(Some("commitSha")).or(bad_commit))
                .into_any_element(),
        );
        fields.push(
            Field::new("Version", text_input(&self.version))
                .optional()
                .hint("What people call it. The short commit when it is empty.")
                .error(self.refusal(Some("version")))
                .into_any_element(),
        );
        dialog_body(
            form(fields),
            [
                button("cancel", "Cancel")
                    .ghost()
                    .on_click(|_, window, cx| close_dialog(window, cx))
                    .into_any_element(),
                primary("create", "Create")
                    .loading(self.work.is("create"))
                    .on_click(cx.listener(|this, _, window, cx| this.create(window, cx)))
                    .into_any_element(),
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::is_commit;

    #[test]
    fn a_commit_is_hexadecimal() {
        assert!(is_commit("8f3c2d1") && is_commit(&"a".repeat(40)));
        assert!(!is_commit("8f3c2d") && !is_commit("main-branch") && !is_commit(&"a".repeat(41)));
    }
}
