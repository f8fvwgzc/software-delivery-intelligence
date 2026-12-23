//! The window around the screens. It knows every [`Route`] but no screen: whoever starts it says how
//! a route is shown.

#[cfg(all(feature = "pictures", target_os = "macos"))]
pub mod pictures;
mod search;
mod session;
mod shell;
mod sidebar;
mod welcome;
mod window;

use gpui::{
    AnyView, App, AppContext as _, Context, Global, IntoElement, ParentElement as _, Render, Styled as _, Window, div,
};
use sdi_ui::parts::{Page, empty, placeholder};
use sdi_ui::{Route, icons};

pub use window::run;

/// Makes the view of a route; `None` for a route it has no view for.
pub type Screens = fn(&Route, &mut Window, &mut App) -> Option<AnyView>;

pub(crate) struct TheScreens(pub Screens);

impl Global for TheScreens {}

/// The view of a place, made anew each time one is opened.
pub(crate) fn open(route: &Route, window: &mut Window, cx: &mut App) -> AnyView {
    let screens = cx.global::<TheScreens>().0;
    screens(route, window, cx).unwrap_or_else(|| cx.new(|_| Nowhere(route.clone())).into())
}

/// A place without a view.
struct Nowhere(Route);

impl Render for Nowhere {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let text = format!("There is no screen for {}.", self.0.path());
        let words = empty(icons::puzzle(), "Not here", text, None, cx);
        Page::new(self.0.title())
            .fill()
            .child(div().size_full().child(placeholder(words)))
    }
}
