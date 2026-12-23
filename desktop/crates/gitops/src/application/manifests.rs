//! What Git says, rendered: every resource in the order a sync applies them, as one text.

use gpui::{
    AnyElement, ClipboardItem, Context, Entity, IntoElement, ParentElement as _, Render, SharedString, Styled as _,
    Subscription, WeakEntity, Window, div,
};
use gpui_component::v_flex;
use sdi_client::models::{Manifests, Role};
use sdi_ui::parts::{CodeView, Frame, Off as _, Shape, empty, ghost, region};
use sdi_ui::theme;
use sdi_ui::{Query, icons, needs, toast};

use super::ApplicationView;
use crate::{fetch, source};

pub struct ManifestsView {
    page: WeakEntity<ApplicationView>,
    manifests: Entity<Query<Manifests>>,
    code: Option<Entity<CodeView>>,
    text: SharedString,
    _subscriptions: Vec<Subscription>,
}

/// One YAML stream of all of them.
fn joined(manifests: &[String]) -> String {
    let documents: Vec<&str> = manifests
        .iter()
        .map(|document| document.trim_start().trim_start_matches("---\n").trim_end())
        .filter(|document| !document.is_empty())
        .collect();
    documents.join("\n---\n")
}

impl ManifestsView {
    pub fn new(page: WeakEntity<ApplicationView>, id: &str, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let manifests = Query::new(fetch::manifests(id), cx);
        let mut subscriptions = vec![cx.observe_in(&manifests, window, |this, _, window, cx| this.build(window, cx))];
        // "Render again" is the page's work.
        if let Some(page) = page.upgrade() {
            subscriptions.push(cx.observe(&page, |_, _, cx| cx.notify()));
        }
        let mut this = Self {
            page,
            manifests,
            code: None,
            text: SharedString::default(),
            _subscriptions: subscriptions,
        };
        this.build(window, cx);
        this
    }

    fn build(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        let Some(manifests) = self.manifests.read(cx).value().cloned() else {
            return;
        };
        let text = SharedString::from(joined(&manifests.manifests));
        if text == self.text {
            return;
        }
        match &self.code {
            Some(code) => code.update(cx, |code, cx| code.show(text.clone(), "yaml", window, cx)),
            None => self.code = Some(CodeView::new(text.clone(), "yaml", window, cx)),
        }
        self.text = text;
    }

    fn again(&self, cx: &mut Context<Self>) -> AnyElement {
        let page = self.page.clone();
        let busy = self.page.upgrade().is_some_and(|page| page.read(cx).work.is("render"));
        ghost("render", "Render again")
            .tooltip("Renders the source again even when its commit is the same, then compares")
            .loading(busy)
            .on_click(move |_, window, cx| {
                page.update(cx, |page, cx| page.refresh(true, window, cx)).ok();
            })
            .off(needs(Role::Member, cx))
    }
}

impl Render for ManifestsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let again = self.again(cx);
        let (count, revision) = self.manifests.read(cx).value().map_or((0, None), |manifests| {
            (manifests.manifests.len(), manifests.revision.clone())
        });
        let code = self.code.clone().filter(|_| count > 0);
        let content = region(&self.manifests, Shape::Text(12), cx, |_, cx| match code {
            Some(code) => div().size_full().child(code).into_any_element(),
            None if revision.is_none() => {
                let text = "It is rendered once its commit is read. \"Render again\" does it now.";
                empty(icons::file_code(), "Git is not read yet", text, None, cx)
            }
            None => {
                let text = "The folder rendered no resources at this commit. Check the folder and how it is rendered.";
                empty(icons::file_code(), "Nothing was rendered", text, None, cx)
            }
        });
        let mut frame = Frame::new("What Git says").fill().flush();
        if count > 0 {
            let text = self.text.to_string();
            let copy = ghost("copy-manifests", "Copy").on_click(move |_, window, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                toast::ok("Copied", window, cx);
            });
            let at = revision.as_deref().map(source::short);
            let hint = match at {
                Some(at) => format!("Rendered from {at}. The values of secrets are masked."),
                None => "The values of secrets are masked.".into(),
            };
            frame = frame.count(count as i64).hint(hint).action(copy);
        }
        v_flex().size_full().gap(theme::SM).child(
            frame
                .action(again)
                .child(div().flex_1().min_h_0().w_full().child(content)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn documents_have_one_line_between_them() {
        let documents = ["---\nkind: A\n\n", "kind: B\n", "\n"].map(String::from);
        assert_eq!(joined(&documents), "kind: A\n---\nkind: B");
    }
}
