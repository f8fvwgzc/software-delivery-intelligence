//! Messages that pass: what was done, or what a change failed at.

use gpui::{App, SharedString, Window};
use gpui_component::WindowExt as _;
use gpui_component::notification::Notification;
use sdi_client::ApiError;

/// Something was done.
pub fn ok(text: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
    window.push_notification(Notification::success(text.into()), cx);
}

/// Something worth knowing.
pub fn note(text: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
    window.push_notification(Notification::info(text.into()), cx);
}

/// A call that changes something failed. Stays until it is closed.
pub fn failed(error: &ApiError, window: &mut Window, cx: &mut App) {
    let message = Notification::error(error.to_string())
        .title(error.title())
        .autohide(false);
    window.push_notification(message, cx);
}
