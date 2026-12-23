//! Data and privacy: what is kept and sent, taking it along, and deleting it.

mod keep;
mod stored;
mod yours;

use std::path::PathBuf;

use gpui::{AnyElement, App, Context, Entity, IntoElement, Render, SharedString, Window};
use sdi_client::models::{DataControls, Role, UpdateDataControlsRequest};
use sdi_ui::parts::{Page, Shape, Width, link, region, stack, tabs};
use sdi_ui::{Fetch, Query, Route, Work, Working, needs};

use crate::{rows, workspace};

/// The data controls of the workspace. The language model settings need them too.
pub fn controls(cx: &App) -> Fetch<DataControls> {
    let id = workspace(cx);
    Fetch::new(format!("data-controls/{id}"), move |api| api.get_data_controls(&id))
}

/// An export that is on this machine now.
struct Saved {
    path: PathBuf,
    bytes: u64,
    /// The parts that are missing, and why.
    missing: Vec<String>,
}

pub struct DataView {
    controls: Entity<Query<DataControls>>,
    /// Whether the table of what is stored is open.
    stored: bool,
    saved: Option<Saved>,
    work: Work,
}

impl Working for DataView {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

impl DataView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let controls = Query::new(controls(cx), cx);
        cx.observe(&controls, |_, _, cx| cx.notify()).detach();
        cx.observe(&sdi_ui::app(cx), |_, _, cx| cx.notify()).detach();
        Self {
            controls,
            stored: false,
            saved: None,
            work: Work::default(),
        }
    }

    fn why(&self, key: &str, cx: &App) -> Option<SharedString> {
        needs(Role::Admin, cx).or_else(|| self.work.is(key).then(|| "Saving…".into()))
    }

    fn change(
        &mut self,
        key: &'static str,
        body: UpdateDataControlsRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let id = workspace(cx);
        self.act(
            key,
            move |api| api.update_data_controls(&id, &body),
            |this, controls, _, cx| this.controls.update(cx, |query, cx| query.put(controls, cx)),
            window,
            cx,
        );
    }
}

impl Render for DataView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let parts = tabs(
            "data-parts",
            [("Controls", None), ("What is stored", None)],
            usize::from(self.stored),
            move |ix, _, cx| {
                view.update(cx, |this, cx| {
                    this.stored = ix == 1;
                    cx.notify();
                });
            },
            cx,
        );
        let page = Page::new("Data and privacy").width(Width::Reading).tabs(parts);
        if self.stored {
            let table = region(&self.controls, Shape::Rows(12), cx, |controls, cx| {
                stored::table(controls, cx)
            });
            return page.action(link(Route::Trust, "Trust documents", cx)).child(table);
        }
        let mut content: Vec<AnyElement> = rows::only_for(
            Role::Admin,
            "Only admins change these settings, and only the owner deletes the workspace.",
            cx,
        )
        .into_iter()
        .collect();
        content.push(region(&self.controls, Shape::Rows(6), cx, |controls, cx| {
            stack(self.keep(controls, cx)).into_any_element()
        }));
        content.push(self.yours(cx));
        page.child(stack(content))
    }
}
