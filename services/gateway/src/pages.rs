//! The few pages a browser ever sees. SDI is a desktop app (`desktop/`);
//! people come here only to sign in, to install the GitHub App, or because
//! they opened the server's address.

use axum::response::Html;

const PAGE: &str = include_str!("pages/landing.html");

/// `title` and `text` are ours, never a caller's: nothing is escaped.
fn page(title: &'static str, text: &'static str) -> Html<String> {
    Html(PAGE.replace("{title}", title).replace("{text}", text))
}

/// `GET /`: what this address is.
pub async fn home() -> Html<String> {
    page(
        "Software Delivery Intelligence",
        "This is an SDI server. Open the SDI app on your computer and connect it to this address.",
    )
}

/// The end of the GitHub App's installation.
pub fn app_installed() -> Html<String> {
    page(
        "The GitHub App is installed",
        "Go back to SDI: the organisation is a workspace there now. This tab can be closed.",
    )
}
