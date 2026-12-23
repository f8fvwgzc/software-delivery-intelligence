//! Gives a diagram another name.

use gpui::{
    App, AppContext as _, Context, Entity, Focusable as _, IntoElement, Render, SharedString, Subscription, Window,
};
use gpui_component::Disableable as _;
use gpui_component::button::ButtonVariants as _;
use gpui_component::input::{InputEvent, InputState};
use sdi_client::models::{Diagram, UpdateDiagramRequest};
use sdi_ui::parts::{Field, button, close_dialog, dialog_body, form, open_dialog, primary, text_input};
use sdi_ui::theme::dp;
use sdi_ui::{Family, Query, Work, Working, touch};

/// What the server takes.
const LONGEST: usize = 120;
const SAVE: &str = "rename";

struct Rename {
    id: SharedString,
    diagram: Entity<Query<Diagram>>,
    title: Entity<InputState>,
    error: Option<SharedString>,
    work: Work,
    _subscription: Subscription,
}

impl Working for Rename {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

pub fn open(id: SharedString, title: &str, diagram: Entity<Query<Diagram>>, window: &mut Window, cx: &mut App) {
    let title = title.to_owned();
    let view = cx.new(|cx| {
        let title = cx.new(|cx| InputState::new(window, cx).default_value(title));
        Rename {
            id,
            diagram,
            _subscription: cx.subscribe_in(&title, window, |this: &mut Rename, _, event, window, cx| match event {
                InputEvent::PressEnter { .. } => this.save(window, cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            }),
            title,
            error: None,
            work: Work::default(),
        }
    });
    let handle = view.read(cx).title.focus_handle(cx);
    open_dialog("Rename the diagram", dp(400.), view, window, cx);
    window.focus(&handle, cx);
}

fn wrong(title: &str) -> Option<String> {
    let long = title.chars().count();
    (long > LONGEST).then(|| format!("{long} letters; {LONGEST} are the most"))
}

impl Rename {
    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let title = self.title.read(cx).value().trim().to_owned();
        if title.is_empty() || wrong(&title).is_some() {
            return;
        }
        self.error = None;
        let id = self.id.clone();
        let body = UpdateDiagramRequest {
            title: Some(title),
            ..UpdateDiagramRequest::default()
        };
        self.act_or(
            SAVE,
            move |api| api.update_diagram(&id, &body),
            |this, renamed, window, cx| {
                this.diagram.update(cx, |diagram, cx| diagram.put(renamed, cx));
                touch([Family::Diagrams], cx);
                close_dialog(window, cx);
            },
            |this, error, _, _| this.error = Some(error.to_string().into()),
            window,
            cx,
        );
    }
}

impl Render for Rename {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = self.title.read(cx).value();
        let error = wrong(title.trim())
            .map(SharedString::from)
            .or_else(|| self.error.clone());
        let field = Field::new("Name", text_input(&self.title)).error(error);
        dialog_body(
            form([field.into_any_element()]),
            [
                button("cancel", "Cancel")
                    .ghost()
                    .on_click(|_, window, cx| close_dialog(window, cx))
                    .into_any_element(),
                primary("rename", "Rename")
                    .loading(self.work.is(SAVE))
                    .disabled(title.trim().is_empty())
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
    fn a_name_may_not_be_too_long() {
        assert_eq!(wrong(&"ä".repeat(LONGEST)), None);
        assert!(wrong(&"a".repeat(LONGEST + 1)).is_some());
    }
}
