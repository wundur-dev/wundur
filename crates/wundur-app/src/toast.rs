//! Short notices in the window's top right (a close button; most fade after a few seconds),
//! or the system's banner when Wundur isn't the window in front and the system can show one.
//! A notice that comes while the window is in the back and no banner can show it (a local
//! build not run from an app bundle, Windows for now) waits, and shows when the person comes
//! back: its few seconds would otherwise pass unseen.

use gpui_kit::component::notification::Notification;
use gpui_kit::component::WindowExt as _;
use gpui_kit::*;

/// Notices waiting for the window to be looked at again.
#[derive(Default)]
struct Waiting(Vec<Notification>);

impl Global for Waiting {}

/// Show `note` in `window` (see the module's notes on where).
pub fn show(note: Notification, window: &mut Window, cx: &mut App) {
    // The background (test) mode's window is never in front: it shows there, to be seen.
    if window.is_window_active() || crate::background() {
        window.push_notification(note, cx);
    } else if system_banners() {
        window.push_notification(note.system(), cx);
    } else {
        cx.default_global::<Waiting>().0.push(note);
    }
}

/// The window is in front again: the notices that waited show now.
pub fn window_active(window: &mut Window, cx: &mut App) {
    if !window.is_window_active() || !cx.has_global::<Waiting>() {
        return;
    }
    for note in std::mem::take(&mut cx.global_mut::<Waiting>().0) {
        window.push_notification(note, cx);
    }
}

/// Whether the system shows Wundur's banners: on macOS, only for an app bundle (a bare
/// binary's are dropped without a word); not in tests or the background (test) mode.
fn system_banners() -> bool {
    if cfg!(test) || crate::background() {
        return false;
    }
    cfg!(target_os = "macos") && std::env::current_exe().is_ok_and(|p| p.to_string_lossy().contains(".app/Contents/MacOS/"))
}
