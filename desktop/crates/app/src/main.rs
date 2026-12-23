//! SDI.app. `sdi-desktop` opens the window; `sdi-desktop picture …` draws pages into files.

use gpui::{AnyView, App, Window};
use sdi_ui::Route;

/// Every group of screens; the first that knows the route shows it.
const SCREENS: [sdi_shell::Screens; 8] = [
    sdi_home::open,
    sdi_projects::open,
    sdi_map::open,
    sdi_delivery::open,
    sdi_pipeline::open,
    sdi_gitops::open,
    sdi_reviews::open,
    sdi_governance::open,
];

fn open(route: &Route, window: &mut Window, cx: &mut App) -> Option<AnyView> {
    SCREENS.iter().find_map(|screens| screens(route, window, cx))
}

fn main() -> anyhow::Result<()> {
    #[cfg(all(feature = "pictures", target_os = "macos"))]
    if std::env::args().nth(1).as_deref() == Some("picture") {
        return sdi_shell::pictures::draw(std::env::args().skip(2), open);
    }
    sdi_shell::run(open);
    Ok(())
}
