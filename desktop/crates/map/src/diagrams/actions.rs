//! What can be done with a diagram from the list and from its own page.

use std::path::PathBuf;

use gpui::{AppContext as _, Context, SharedString, Window};
use sdi_client::models::{Diagram, DiagramKind};
use sdi_ui::parts::{Confirm, confirm};
use sdi_ui::{Family, Route, Working, go, toast, touch};

pub const DELETE: &str = "delete";

/// Asks first: what was edited is gone for good.
pub fn delete<V: Working>(diagram: &Diagram, leave: Option<Route>, window: &mut Window, cx: &mut Context<V>) {
    let (id, title) = (diagram.id.clone(), diagram.title.clone());
    let text = format!("“{title}” is removed. {}", after(diagram));
    let view = cx.weak_entity();
    let on_ok = move |window: &mut Window, cx: &mut gpui::App| {
        let (id, title, leave) = (id.clone(), title.clone(), leave.clone());
        let begun = view.update(cx, |this, cx| {
            this.act(
                DELETE,
                move |api| api.delete_diagram(&id),
                move |_, _, window, cx| {
                    toast::ok(format!("{title} is deleted"), window, cx);
                    touch([Family::Diagrams], cx);
                    if let Some(leave) = leave {
                        go(leave, cx);
                    }
                },
                window,
                cx,
            );
        });
        // The page may be left by now; then nobody asked for it any more.
        begun.ok();
    };
    let ask = Confirm::new("Delete this diagram?", text, "Delete").danger();
    confirm(ask, on_ok, window, cx);
}

/// Whether it can be had again.
fn after(diagram: &Diagram) -> &'static str {
    match diagram.source.as_str() {
        "generated" if diagram.kind != DiagramKind::Custom => "It can be drawn again from the scan at any time.",
        "generated" => "Other words may draw something else, so it cannot be had back.",
        _ => "What was written by hand cannot be had back.",
    }
}

/// Asks where to, writes the drawing there, and says how it went.
pub fn save_svg<V: 'static>(name: String, svg: String, window: &mut Window, cx: &mut Context<V>) {
    let home = std::env::home_dir().unwrap_or_else(|| PathBuf::from("/"));
    let folder = Some(home.join("Downloads")).filter(|p| p.is_dir()).unwrap_or(home);
    let asked = cx.prompt_for_new_path(&folder, Some(&name));
    cx.spawn_in(window, async move |_, cx| {
        // No path means that the person closed the dialog.
        let Ok(Ok(Some(path))) = asked.await else { return };
        let name: SharedString = path
            .file_name()
            .unwrap_or(path.as_os_str())
            .to_string_lossy()
            .into_owned()
            .into();
        let written = cx.background_spawn(async move { std::fs::write(path, svg) }).await;
        // The window may be closed by now; then nobody is there to be told.
        let _ = cx.update(|window, cx| match written {
            Ok(()) => toast::ok(format!("Saved as {name}"), window, cx),
            Err(error) => toast::note(format!("{name} was not saved. {error}"), window, cx),
        });
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_nobody_edited_comes_back() {
        let of = |source: &str, kind| {
            after(&Diagram {
                source: source.into(),
                kind,
                ..Diagram::default()
            })
        };
        assert!(of("generated", DiagramKind::Architecture).contains("again"));
        assert!(of("edited", DiagramKind::Architecture).contains("cannot"));
        assert!(of("mermaid", DiagramKind::Custom).contains("by hand"));
    }
}
