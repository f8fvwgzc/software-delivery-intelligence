//! Asks for a diagram: which kind, and what to look at.

use gpui::{App, AppContext as _, Context, Entity, IntoElement, Render, SharedString, Subscription, Window};
use gpui_component::button::ButtonVariants as _;
use gpui_component::input::TextareaState;
use sdi_client::models::{DiagramKind, GenerateDiagramRequest};
use sdi_ui::parts::{
    Field, Pick, Tone, button, choice, close_dialog, dialog_body, form, note, open_dialog, primary, text_area,
};
use sdi_ui::theme::dp;
use sdi_ui::{Family, Route, Work, Working, go, toast, touch};

use super::{mermaid, words};

const SEND: &str = "generate";

pub struct Generate {
    project: SharedString,
    kind: DiagramKind,
    prompt: Entity<TextareaState>,
    /// Somebody tried to send it: what is missing is said from now on.
    tried: bool,
    error: Option<SharedString>,
    work: Work,
    _subscription: Subscription,
}

impl Working for Generate {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

pub fn open(project: SharedString, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| {
        let prompt = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(4)
                .placeholder("How a refund gets to the ledger")
        });
        Generate {
            project,
            kind: DiagramKind::Architecture,
            _subscription: cx.observe(&prompt, |_, _, cx| cx.notify()),
            prompt,
            tried: false,
            error: None,
            work: Work::default(),
        }
    });
    open_dialog("New diagram", dp(460.), view, window, cx);
}

/// What is wrong with the words, if anything. Source is checked here: the person is still at it.
fn wrong(kind: DiagramKind, prompt: &str) -> Option<String> {
    if kind != DiagramKind::Custom {
        return None;
    }
    if prompt.is_empty() {
        return Some("Say what to draw, or paste Mermaid source".into());
    }
    let source = mermaid::is_source(prompt)
        .then(|| mermaid::read(prompt).err())
        .flatten();
    source.map(|trouble| trouble.told())
}

impl Generate {
    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tried = true;
        self.error = None;
        cx.notify();
        let prompt = self.prompt.read(cx).value().trim().to_owned();
        if wrong(self.kind, &prompt).is_some() {
            return;
        }
        let project = self.project.clone();
        let body = GenerateDiagramRequest {
            kind: self.kind,
            prompt: Some(prompt).filter(|p| !p.is_empty()),
        };
        self.act_or(
            SEND,
            move |api| api.generate_diagram(&project, &body),
            |this, diagram, window, cx| {
                close_dialog(window, cx);
                let size = words::size(&diagram)
                    .map(|size| format!(": {size}"))
                    .unwrap_or_default();
                toast::ok(format!("{} is drawn{size}", diagram.title), window, cx);
                touch([Family::Diagrams], cx);
                go(Route::diagram(this.project.clone(), diagram.id), cx);
            },
            |this, error, _, _| this.error = Some(error.to_string().into()),
            window,
            cx,
        );
    }
}

impl Render for Generate {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity().downgrade();
        let picks = words::KINDS
            .into_iter()
            .map(|kind| {
                let view = view.clone();
                Pick::new(words::kind(kind), move |_, cx| {
                    view.update(cx, |this, cx| {
                        this.kind = kind;
                        this.tried = false;
                        cx.notify();
                    })
                    .ok();
                })
                .chosen(kind == self.kind)
            })
            .collect();
        let custom = self.kind == DiagramKind::Custom;
        let kind =
            Field::new("Kind", choice("kind", words::kind(self.kind), picks, false)).hint(words::about(self.kind));
        let text = self.prompt.read(cx).value();
        let wrong = self.tried.then(|| wrong(self.kind, text.trim())).flatten();
        let prompt = if custom {
            Field::new("Words or Mermaid source", text_area(&self.prompt))
                .hint("Pasted Mermaid is kept as it is: the drawing follows it from then on.")
        } else {
            Field::new("What to look at", text_area(&self.prompt))
                .optional()
                .hint("Without it the whole repository is drawn.")
        };
        let mut fields = vec![kind.into_any_element(), prompt.error(wrong).into_any_element()];
        if let Some(error) = &self.error {
            fields.push(note(Tone::Bad, error.clone(), None, cx));
        }
        dialog_body(
            form(fields),
            [
                button("cancel", "Cancel")
                    .ghost()
                    .on_click(|_, window, cx| close_dialog(window, cx))
                    .into_any_element(),
                primary("generate", "Draw it")
                    .loading(self.work.is(SEND))
                    .on_click(cx.listener(|this, _, window, cx| this.send(window, cx)))
                    .into_any_element(),
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_custom_diagram_needs_words() {
        assert_eq!(wrong(DiagramKind::Architecture, ""), None);
        assert!(wrong(DiagramKind::Custom, "").is_some());
        assert_eq!(wrong(DiagramKind::Custom, "how a refund works"), None);
    }

    #[test]
    fn pasted_source_is_checked_before_it_is_sent() {
        assert_eq!(wrong(DiagramKind::Custom, "flowchart LR\n a --> b"), None);
        let told = wrong(DiagramKind::Custom, "flowchart LR\n a[b").unwrap_or_default();
        assert!(told.starts_with("Line 2"), "{told}");
    }
}
