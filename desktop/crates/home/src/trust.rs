//! What SDI stores and never does: TRUST.md and PRIVACY.md of this version, as they are.

use gpui::{Context, IntoElement, Render, Window};
use sdi_ui::parts::{Page, Width, markdown, tabs};

const DOCUMENTS: [(&str, &str); 2] = [
    ("What we store", include_str!("../../../../TRUST.md")),
    ("Privacy", include_str!("../../../../PRIVACY.md")),
];

#[derive(Default)]
pub struct TrustView {
    shown: usize,
}

impl Render for TrustView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (name, text) = DOCUMENTS[self.shown];
        let view = cx.entity();
        let choice = tabs(
            "documents",
            DOCUMENTS.map(|(name, _)| (name, None)),
            self.shown,
            move |ix, _, cx| {
                view.update(cx, |view, cx| {
                    view.shown = ix;
                    cx.notify();
                });
            },
            cx,
        );
        Page::new("Trust")
            .width(Width::Reading)
            .tabs(choice)
            .child(markdown(name, text, cx))
    }
}
