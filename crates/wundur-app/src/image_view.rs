//! An image shown over the whole window, as large as it fits: a picture in the chat (a pasted
//! one, one sent with a message, a screenshot a tool looked at) opened full size. Copy (or
//! Cmd+C) puts the image itself on the clipboard; a Close button, Esc, or a click beside it
//! closes it.
//!
//! It zooms where the pointer is, to where each of its pixels is a block: a click on it, a pinch,
//! a mouse's wheel, Cmd and scrolling, or + and -. Zoomed in, dragging or two fingers move it.

use std::path::PathBuf;

use gpui_kit::component::{Icon, IconName, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::*;

/// Left free round an image that isn't zoomed.
const EDGE: f32 = 56.0;
/// The most points one of its pixels is drawn over.
const CLOSEST: f32 = 24.0;
/// What + and - change it by.
const STEP: f32 = 1.5;

/// The image shown, if any.
#[derive(Default)]
struct Shown {
    path: Option<PathBuf>,
    /// It was copied (the button says so).
    copied: bool,
    /// Its size in pixels; none for a drawing without one, which is as large as it fits.
    pixels: Option<(f32, f32)>,
    view: View,
    /// Where a press began, where it was last, and whether it has moved: a drag, not a click.
    press: Option<(Point<Pixels>, Point<Pixels>)>,
    dragged: bool,
}
impl Global for Shown {}

/// How an image is looked at: how much larger than it fits, and how far its middle is from the
/// window's, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
struct View {
    zoom: f32,
    off: (f32, f32),
}

impl Default for View {
    fn default() -> Self {
        View { zoom: 1.0, off: (0.0, 0.0) }
    }
}

/// An image in a window: its size in pixels, the window's in points, and the screen's pixels to a
/// point.
#[derive(Clone, Copy)]
struct Room {
    image: (f32, f32),
    window: (f32, f32),
    scale: f32,
}

impl Room {
    fn free(&self) -> (f32, f32) {
        ((self.window.0 - 2.0 * EDGE).max(1.0), (self.window.1 - 2.0 * EDGE).max(1.0))
    }

    /// Points to one of its pixels when it just fits.
    fn fit(&self) -> f32 {
        let free = self.free();
        (free.0 / self.image.0.max(1.0)).min(free.1 / self.image.1.max(1.0))
    }

    /// The zoom at which each of its pixels is one of the screen's.
    fn actual(&self) -> f32 {
        1.0 / (self.scale * self.fit())
    }

    fn most(&self) -> f32 {
        (CLOSEST / self.fit()).max(4.0)
    }

    /// Its size on the window, in points.
    fn size(&self, v: View) -> (f32, f32) {
        let k = self.fit() * v.zoom;
        (self.image.0 * k, self.image.1 * k)
    }

    /// No further off than its edge.
    fn held(&self, mut v: View) -> View {
        let (size, free) = (self.size(v), self.free());
        let most = (((size.0 - free.0) * 0.5).max(0.0), ((size.1 - free.1) * 0.5).max(0.0));
        v.off = (v.off.0.clamp(-most.0, most.0), v.off.1.clamp(-most.1, most.1));
        v
    }

    /// Zoomed to `zoom`, with what is at `at` (points in the window) staying there.
    fn zoomed(&self, v: View, zoom: f32, at: (f32, f32)) -> View {
        let zoom = if zoom.is_finite() { zoom.clamp(1.0, self.most()) } else { v.zoom };
        let k = zoom / v.zoom;
        let from = (at.0 - self.window.0 * 0.5, at.1 - self.window.1 * 0.5);
        self.held(View { zoom, off: (from.0 - (from.0 - v.off.0) * k, from.1 - (from.1 - v.off.1) * k) })
    }

    /// What a click on it does: its real size, or twice what fits when that is no larger; and back.
    fn clicked(&self, v: View, at: (f32, f32)) -> View {
        if v.zoom > 1.001 { View::default() } else { self.zoomed(v, if self.actual() > 1.2 { self.actual() } else { 2.0 }, at) }
    }

    fn is_on(&self, v: View, at: (f32, f32)) -> bool {
        let size = self.size(v);
        (at.0 - self.window.0 * 0.5 - v.off.0).abs() <= size.0 * 0.5 && (at.1 - self.window.1 * 0.5 - v.off.1).abs() <= size.1 * 0.5
    }
}

fn pair(p: Point<Pixels>) -> (f32, f32) {
    (f32::from(p.x), f32::from(p.y))
}

fn room_for(shown: &Shown, window: &Window) -> Room {
    let size = window.viewport_size();
    let all = (f32::from(size.width), f32::from(size.height));
    let room = Room { image: (1.0, 1.0), window: all, scale: window.scale_factor() };
    Room { image: shown.pixels.unwrap_or(room.free()), ..room }
}

/// Look at it another way.
fn change(window: &mut Window, cx: &mut App, to: impl FnOnce(&Room, View) -> View) {
    let shown = cx.default_global::<Shown>();
    let room = room_for(shown, window);
    shown.view = to(&room, shown.view);
    cx.refresh_windows();
}

/// A key pressed while an image is open: whether it was one for it.
pub fn key(key: &str, window: &mut Window, cx: &mut App) -> bool {
    if !is_open(cx) {
        return false;
    }
    let by = match key {
        "=" | "+" => STEP,
        "-" | "_" => 1.0 / STEP,
        "0" => 0.0,
        _ => return false,
    };
    change(window, cx, |r, v| r.zoomed(v, v.zoom * by, (r.window.0 * 0.5, r.window.1 * 0.5)));
    true
}

pub fn show(path: PathBuf, cx: &mut App) {
    let pixels = image::ImageReader::open(&path).ok().and_then(|r| r.with_guessed_format().ok()?.into_dimensions().ok()).filter(|p| p.0 > 0 && p.1 > 0);
    cx.set_global(Shown { path: Some(path), pixels: pixels.map(|p| (p.0 as f32, p.1 as f32)), ..Default::default() });
    cx.refresh_windows();
}

pub fn close(cx: &mut App) {
    // Its full-size pixels go with it (the small one in the chat stays).
    if let Some(path) = cx.try_global::<Shown>().and_then(|s| s.path.clone()) {
        crate::thumbs::release(&path, crate::thumbs::FULL, cx);
        crate::thumbs::release(&path, crate::thumbs::EVERY, cx);
    }
    cx.set_global(Shown::default());
    cx.refresh_windows();
}

pub fn is_open(cx: &App) -> bool {
    cx.try_global::<Shown>().is_some_and(|s| s.path.is_some())
}

/// The format of an image file, by its first bytes (then its extension).
fn format_of(bytes: &[u8], path: &std::path::Path) -> ImageFormat {
    match bytes {
        [0x89, b'P', b'N', b'G', ..] => ImageFormat::Png,
        [0xFF, 0xD8, ..] => ImageFormat::Jpeg,
        [b'G', b'I', b'F', ..] => ImageFormat::Gif,
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => ImageFormat::Webp,
        [b'B', b'M', ..] => ImageFormat::Bmp,
        _ => match path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref() {
            Some("jpg" | "jpeg") => ImageFormat::Jpeg,
            Some("gif") => ImageFormat::Gif,
            Some("webp") => ImageFormat::Webp,
            Some("svg") => ImageFormat::Svg,
            _ => ImageFormat::Png,
        },
    }
}

/// Put the shown image on the clipboard (the image, not its path): pasted into another app,
/// it comes out as a picture. True when there was one to copy.
pub fn copy(cx: &mut App) -> bool {
    let Some(path) = cx.try_global::<Shown>().and_then(|s| s.path.clone()) else { return false };
    let Ok(bytes) = std::fs::read(&path) else { return false };
    let format = format_of(&bytes, &path);
    cx.write_to_clipboard(ClipboardItem::new_image(&Image::from_bytes(format, bytes)));
    cx.default_global::<Shown>().copied = true;
    cx.refresh_windows();
    true
}

/// The overlay, over everything: the window's last child, and painted after the parts that
/// are themselves painted late (the chat's working line, menus), with its dimmed backdrop.
pub fn render(window: &Window, cx: &App) -> Option<AnyElement> {
    let shown = cx.try_global::<Shown>()?;
    let (path, copied) = (shown.path.clone()?, shown.copied);
    let (room, view) = (room_for(shown, window), shown.view);
    // The window may have become smaller since.
    let view = room.held(view);
    let size = room.size(view);
    let zoomed = view.zoom > 1.001;
    // Its longer side on the screen, for as many of its pixels as that shows.
    let sharp = zoomed && size.0.max(size.1) * room.scale > crate::thumbs::FULL as f32 && shown.pixels.is_some_and(|p| p.0.max(p.1) > crate::thumbs::FULL as f32);
    let picture = |max: u32| crate::thumbs::picture(&path, max).absolute().inset_0().size_full().object_fit(ObjectFit::Contain);
    let dragging = shown.press.is_some() && shown.dragged;
    // A pill-shaped button over the image's top right.
    let pill = |id: &'static str| {
        div()
            .id(id)
            .h(px(34.))
            .px(px(14.))
            .flex()
            .items_center()
            .gap(px(6.))
            .rounded_full()
            .bg(gpui_kit::white().opacity(0.92))
            .text_color(gpui_kit::black())
            .text_size(px(14.))
            .font_weight(FontWeight::MEDIUM)
            .shadow_md()
            .hover(|d| d.bg(gpui_kit::white()))
    };
    Some(deferred(
        div()
            .id("image-view")
            .absolute()
            .inset_0()
            .occlude()
            .bg(gpui_kit::black().opacity(0.82))
            .overflow_hidden()
            .map(|d| if dragging { d.cursor(CursorStyle::ClosedHand) } else if zoomed { d.cursor(CursorStyle::OpenHand) } else { d.cursor_pointer() })
            .on_mouse_down(MouseButton::Left, |ev, _, cx| {
                let s = cx.default_global::<Shown>();
                (s.press, s.dragged) = (Some((ev.position, ev.position)), false);
            })
            .on_mouse_move(|ev, window, cx| {
                let s = cx.default_global::<Shown>();
                let Some((from, last)) = s.press else { return };
                // Let go of outside the window.
                if ev.pressed_button != Some(MouseButton::Left) {
                    s.press = None;
                    return;
                }
                let (began, was, now) = (pair(from), pair(last), pair(ev.position));
                s.press = Some((from, ev.position));
                s.dragged |= (now.0 - began.0).hypot(now.1 - began.1) > 4.0;
                if s.dragged {
                    change(window, cx, |r, v| r.held(View { off: (v.off.0 + now.0 - was.0, v.off.1 + now.1 - was.1), ..v }));
                }
            })
            .on_pinch(|ev, window, cx| {
                let (at, by) = (pair(ev.position), 1.0 + ev.delta);
                change(window, cx, |r, v| r.zoomed(v, v.zoom * by.max(0.1), at));
            })
            .on_scroll(|ev, window, cx| {
                cx.stop_propagation();
                let by = pair(ev.delta.pixel_delta(px(20.)));
                // Two fingers move it, as in any picture on a Mac; a wheel has no other way to zoom.
                let zooms = ev.modifiers.secondary(cx) || matches!(ev.delta, ScrollDelta::Lines(_));
                let at = pair(ev.position);
                change(window, cx, |r, v| if zooms { r.zoomed(v, v.zoom * (by.1 / 120.0).clamp(-1.0, 1.0).exp(), at) } else { r.held(View { off: (v.off.0 + by.0, v.off.1 + by.1), ..v }) });
            })
            .on_click(|ev, window, cx| {
                let s = cx.default_global::<Shown>();
                s.press = None;
                if std::mem::take(&mut s.dragged) {
                    return cx.refresh_windows();
                }
                let at = pair(ev.position());
                if room_for(s, window).is_on(s.view, at) { change(window, cx, |r, v| r.clicked(v, at)) } else { close(cx) }
            })
            .child(
                div()
                    .absolute()
                    .left(px((room.window.0 - size.0) * 0.5 + view.off.0))
                    .top(px((room.window.1 - size.1) * 0.5 + view.off.1))
                    .w(px(size.0))
                    .h(px(size.1))
                    // Under it until every pixel is read.
                    .child(picture(crate::thumbs::FULL))
                    .when(sharp, |d| d.child(picture(crate::thumbs::EVERY))),
            )
            .child(
                div()
                    .absolute()
                    .top(px(14.))
                    .right(px(14.))
                    .flex()
                    .gap(px(8.))
                    .child(pill("image-view-out").child("\u{2212}").on_click(|_, window, cx| {
                        cx.stop_propagation();
                        key("-", window, cx);
                    }))
                    .child(pill("image-view-size").child(format!("{:.0}%", view.zoom / room.actual() * 100.0)).on_click(|_, window, cx| {
                        cx.stop_propagation();
                        change(window, cx, |r, v| r.clicked(v, (r.window.0 * 0.5, r.window.1 * 0.5)));
                    }))
                    .child(pill("image-view-in").child("+").on_click(|_, window, cx| {
                        cx.stop_propagation();
                        key("+", window, cx);
                    }))
                    .child(
                        pill("image-view-copy")
                            .child(Icon::new(if copied { IconName::Check } else { IconName::Copy }).small())
                            .child(if copied { "Copied" } else { "Copy" })
                            .on_click(|_, _, cx| {
                                cx.stop_propagation();
                                copy(cx);
                            }),
                    )
                    .child(pill("image-view-close").child(Icon::new(IconName::Close).small()).child("Close").on_click(|_, _, cx| {
                        cx.stop_propagation();
                        close(cx)
                    })),
            )
            .child(
                div()
                    .absolute()
                    .bottom(px(18.))
                    .left_0()
                    .right_0()
                    .flex()
                    .justify_center()
                    // On its own dark strip: the picture under it can be any colour.
                    .child(
                        div()
                            .px(px(10.))
                            .py(px(4.))
                            .rounded(px(12.))
                            .bg(gpui_kit::black().opacity(0.6))
                            .text_size(px(12.))
                            .text_color(gpui_kit::white().opacity(0.9))
                            .child(if zoomed { "Drag to move · Pinch, or + and \u{2212}, to zoom · Click, or 0, to fit · Esc closes it" } else { "Click, pinch, or + to zoom in · Cmd+C copies it · Esc, or a click beside it, closes it" }),
                    ),
            ),
    )
    // Above every other late part (menus use 1 and 2).
    .with_priority(100)
    .into_any_element())
}

#[cfg(test)]
mod tests {
    // Not `super::*`: gpui's own `test` attribute would come with it.
    use super::{CLOSEST, Room, View};

    /// A tall picture, larger than the window.
    const TALL: Room = Room { image: (3600.0, 5673.0), window: (1500.0, 940.0), scale: 2.0 };

    #[test]
    fn it_fits_at_first_and_zooms_to_blocks() {
        let size = TALL.size(View::default());
        assert!((size.1 - 828.0).abs() < 0.01 && size.0 < 1388.0);
        let far = TALL.zoomed(View::default(), 1e9, (750.0, 470.0));
        assert!((TALL.size(far).0 / 3600.0 - CLOSEST).abs() < 0.01);
        assert_eq!(TALL.zoomed(far, 0.0, (3.0, 9.0)), View::default());
        assert_eq!(TALL.zoomed(far, f32::NAN, (750.0, 470.0)).zoom, far.zoom);
        // A picture of a few pixels too.
        let tiny = Room { image: (16.0, 16.0), ..TALL };
        assert!(tiny.most() >= 4.0 && tiny.actual() < 1.0);
    }

    #[test]
    fn what_is_under_the_pointer_stays_there() {
        let at = (700.0, 300.0);
        // Where in the picture that is, from its middle, in its pixels.
        let under = |v: View| { let k = TALL.fit() * v.zoom; ((at.0 - 750.0 - v.off.0) / k, (at.1 - 470.0 - v.off.1) / k) };
        let mut v = TALL.zoomed(View::default(), 6.0, at);
        let first = under(v);
        let start = under(View::default());
        assert!((first.0 - start.0).abs() < 0.5 && (first.1 - start.1).abs() < 0.5);
        for zoom in [9.0, 30.0, 12.0] {
            v = TALL.zoomed(v, zoom, at);
            assert!((under(v).0 - first.0).abs() < 0.5 && (under(v).1 - first.1).abs() < 0.5);
        }
    }

    #[test]
    fn it_never_leaves_the_window() {
        let v = TALL.held(View { zoom: 5.0, off: (1e6, -1e6) });
        let size = TALL.size(v);
        assert!((v.off.0 - (size.0 - 1388.0) * 0.5).abs() < 0.01 && (v.off.1 + (size.1 - 828.0) * 0.5).abs() < 0.01);
        assert_eq!(TALL.held(View { zoom: 1.0, off: (50.0, 50.0) }), View::default());
    }

    #[test]
    fn a_click_is_its_real_size_and_back() {
        let v = TALL.clicked(View::default(), (750.0, 470.0));
        assert!((TALL.size(v).0 * 2.0 - 3600.0).abs() < 0.1);
        assert_eq!(TALL.clicked(v, (1.0, 1.0)), View::default());
        let small = Room { image: (200.0, 100.0), ..TALL };
        assert_eq!(small.clicked(View::default(), (750.0, 470.0)).zoom, 2.0);
        assert!(TALL.is_on(View::default(), (750.0, 100.0)) && !TALL.is_on(View::default(), (100.0, 470.0)) && TALL.is_on(v, (100.0, 470.0)));
    }
}
