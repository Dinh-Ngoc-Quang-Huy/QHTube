//! Mini player: a small card with the cover, the title and the transport, kept
//! above other windows unless unpinned. While it is up the main window is hidden,
//! so the app has no button on the taskbar; the expand button brings it back.
//! The card itself is a tool window, which never gets a taskbar button.
use crate::player::controller::player;
use crate::ui::*;
use std::cell::Cell;
use std::rc::Rc;

const WIDTH: f32 = 400.;
const HEIGHT: f32 = 112.;
/// How far the card zooms out and in, as a factor of its first size.
const MIN_ZOOM: f32 = 0.8;
const MAX_ZOOM: f32 = 2.;
/// Rows of "Up next" in sight; the rest scrolls.
const QUEUE_ROWS: f32 = 5.;
const QUEUE_ROW: f32 = 40.;
const QUEUE_HEIGHT: f32 = QUEUE_ROWS * QUEUE_ROW + 12.;
/// Where the card was last moved to.
const PLACE_KEY: &str = "mini_window";

#[derive(Default)]
struct MiniWindow(Option<Open>);
impl Global for MiniWindow {}

#[derive(Clone, Copy)]
struct Open {
    mini: AnyWindowHandle,
    main: AnyWindowHandle,
    /// The main window's native handle, to show it again without borrowing it.
    main_hwnd: isize,
}

fn current(cx: &App) -> Option<Open> {
    cx.try_global::<MiniWindow>().and_then(|m| m.0)
}

pub fn handle(cx: &App) -> Option<AnyWindowHandle> {
    current(cx).map(|o| o.mini)
}

pub fn is_open(cx: &App) -> bool {
    current(cx).is_some()
}

#[cfg(windows)]
pub(super) mod native {
    use gpui_kit::Window;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    #[repr(C)]
    pub struct Rect {
        pub left: i32,
        pub top: i32,
        pub right: i32,
        pub bottom: i32,
    }
    #[repr(C)]
    struct MonitorInfo {
        size: u32,
        monitor: Rect,
        work: Rect,
        flags: u32,
    }
    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn ShowWindowAsync(hwnd: isize, cmd: i32) -> i32;
        fn SetForegroundWindow(hwnd: isize) -> i32;
        fn PostMessageW(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> i32;
        fn SetWindowPos(hwnd: isize, after: isize, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
        fn GetWindowRect(hwnd: isize, rect: *mut Rect) -> i32;
        fn GetClientRect(hwnd: isize, rect: *mut Rect) -> i32;
        fn GetCursorPos(point: *mut Point) -> i32;
        fn MonitorFromWindow(hwnd: isize, flags: u32) -> isize;
        fn GetMonitorInfoW(monitor: isize, info: *mut MonitorInfo) -> i32;
    }
    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOMOVE: u32 = 0x0002;
    const SWP_NOZORDER: u32 = 0x0004;
    const SWP_NOACTIVATE: u32 = 0x0010;
    const SWP_ASYNCWINDOWPOS: u32 = 0x4000;

    pub fn id(window: &Window) -> Option<isize> {
        match HasWindowHandle::window_handle(window).ok()?.as_raw() {
            RawWindowHandle::Win32(w) => Some(w.hwnd.get()),
            _ => None,
        }
    }

    // SAFETY (all below): plain Win32 calls on windows owned by this process; a
    // handle that has gone away only makes the call fail.
    pub fn hide(hwnd: isize) {
        unsafe { ShowWindowAsync(hwnd, 0) };
    }

    pub fn show(hwnd: isize) {
        unsafe {
            ShowWindowAsync(hwnd, 5);
            SetForegroundWindow(hwnd);
        }
    }

    pub fn request_close(hwnd: isize) {
        unsafe { PostMessageW(hwnd, 0x0010, 0, 0) };
    }

    pub fn set_topmost(window: &Window, on: bool) {
        let Some(hwnd) = id(window) else { return };
        let after = if on { -1 } else { -2 };
        unsafe { SetWindowPos(hwnd, after, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS) };
    }

    /// Whether the pointer is over the window's rectangle, its frame included.
    pub fn pointer_inside(window: &Window) -> bool {
        let Some(hwnd) = id(window) else { return true };
        let mut r = Rect { left: 0, top: 0, right: 0, bottom: 0 };
        let mut at = Point { x: 0, y: 0 };
        if unsafe { GetWindowRect(hwnd, &mut r) == 0 || GetCursorPos(&mut at) == 0 } {
            return true;
        }
        at.x >= r.left && at.x < r.right && at.y >= r.top && at.y < r.bottom
    }

    /// Sizes the card so its dragged corner (`left`, `top` say which) follows the
    /// pointer, keeping the shape `width` by `height` within `zoom` of it.
    pub fn zoom_to_pointer(window: &Window, left: bool, top: bool, width: f32, height: f32, zoom: (f32, f32)) {
        let Some(hwnd) = id(window) else { return };
        let scale = window.scale_factor();
        unsafe {
            let mut r = Rect { left: 0, top: 0, right: 0, bottom: 0 };
            let mut inner = Rect { left: 0, top: 0, right: 0, bottom: 0 };
            let mut at = Point { x: 0, y: 0 };
            if GetWindowRect(hwnd, &mut r) == 0 || GetClientRect(hwnd, &mut inner) == 0 || GetCursorPos(&mut at) == 0 {
                return;
            }
            // what the window has around its contents
            let (fw, fh) = (r.right - r.left - inner.right, r.bottom - r.top - inner.bottom);
            let to = if left { r.right - at.x } else { at.x - r.left };
            let w = ((to - fw) as f32).clamp(width * zoom.0 * scale, width * zoom.1 * scale);
            let (w, h) = (w.round() as i32 + fw, (w * height / width).round() as i32 + fh);
            if (w, h) == (r.right - r.left, r.bottom - r.top) {
                return;
            }
            let x = if left { r.right - w } else { r.left };
            let y = if top { r.bottom - h } else { r.top };
            SetWindowPos(hwnd, 0, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
        }
    }

    /// Makes the card `extra` logical pixels taller (or shorter), moving it up
    /// when it would reach past the bottom of the screen.
    pub fn grow(window: &Window, height: f32, extra: f32) {
        let Some(hwnd) = id(window) else { return };
        let scale = window.scale_factor();
        unsafe {
            let mut r = Rect { left: 0, top: 0, right: 0, bottom: 0 };
            if GetWindowRect(hwnd, &mut r) == 0 {
                return;
            }
            let h = ((height + extra) * scale).round() as i32;
            let mut top = r.top;
            let mut info = MonitorInfo {
                size: std::mem::size_of::<MonitorInfo>() as u32,
                monitor: Rect { left: 0, top: 0, right: 0, bottom: 0 },
                work: Rect { left: 0, top: 0, right: 0, bottom: 0 },
                flags: 0,
            };
            if GetMonitorInfoW(MonitorFromWindow(hwnd, 2), &mut info) != 0 && top + h > info.work.bottom {
                top = (info.work.bottom - h).max(info.work.top);
            }
            SetWindowPos(hwnd, 0, r.left, top, r.right - r.left, h, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
        }
    }
}

#[cfg(not(windows))]
pub(super) mod native {
    use gpui_kit::{Window, px, size};

    pub fn id(_: &Window) -> Option<isize> {
        Some(0)
    }
    pub fn hide(_: isize) {}
    pub fn show(_: isize) {}
    pub fn request_close(_: isize) {}
    pub fn set_topmost(_: &Window, _: bool) {}
    pub fn pointer_inside(window: &Window) -> bool {
        window.is_window_hovered()
    }
    pub fn zoom_to_pointer(_: &Window, _: bool, _: bool, _: f32, _: f32, _: (f32, f32)) {}
    pub fn grow(window: &mut Window, height: f32, extra: f32) {
        let width = window.bounds().size.width;
        window.resize(size(width, px(height + extra)));
    }
}

fn saved_place(cx: &App) -> Option<(Bounds<Pixels>, DisplayId)> {
    let v: serde_json::Value = serde_json::from_str(&crate::store::kv_get(PLACE_KEY)?).ok()?;
    let f = |k: &str| v.get(k).and_then(|x| x.as_f64()).map(|x| px(x as f32));
    let zoom = f("w").map_or(1., |w| (f32::from(w) / WIDTH).clamp(MIN_ZOOM, MAX_ZOOM));
    let b = Bounds::new(point(f("x")?, f("y")?), size(px(WIDTH * zoom), px(HEIGHT * zoom)));
    let id = v.get("display")?.as_str()?;
    let display = cx.displays().into_iter().find(|d| d.uuid().is_ok_and(|u| u.to_string() == id))?;
    display.bounds().contains(&b.center()).then(|| (b, display.id()))
}

fn save_place(window: &Window, cx: &App) {
    let b = window.bounds();
    let Some(display) = window.display(cx).and_then(|d| d.uuid().ok()) else { return };
    let v = serde_json::json!({
        "x": f32::from(b.origin.x), "y": f32::from(b.origin.y),
        "w": f32::from(b.size.width),
        "display": display.to_string(),
    });
    crate::store::kv_set(PLACE_KEY, &v.to_string());
}

/// The bottom right corner of the primary display.
fn default_place(cx: &App) -> Bounds<Pixels> {
    let size = size(px(WIDTH), px(HEIGHT));
    let origin = cx
        .primary_display()
        .map(|d| {
            let b = d.bounds();
            point(b.origin.x + b.size.width - size.width - px(24.), b.origin.y + b.size.height - size.height - px(72.))
        })
        .unwrap_or(point(px(80.), px(80.)));
    Bounds::new(origin, size)
}

/// Puts up the card and hides the main window, which `window` is. Deferred, as
/// opening a window from inside another window's event handler isn't possible.
pub fn open(window: &mut Window, cx: &mut App) {
    if is_open(cx) || player(cx).read(cx).video.is_none() {
        return;
    }
    crate::ui::app::exit_fullscreen(window, cx);
    let main = window.window_handle();
    let Some(main_hwnd) = native::id(window) else { return };
    cx.defer(move |cx| open_now(main, main_hwnd, cx));
}

fn open_now(main: AnyWindowHandle, main_hwnd: isize, cx: &mut App) {
    if is_open(cx) {
        return;
    }
    if let Some(pip) = crate::ui::pip::handle(cx) {
        let _ = pip.update(cx, |_, window, cx| crate::ui::pip::close(window, cx));
    }
    let (bounds, display_id) = match saved_place(cx) {
        Some((b, display)) => (b, Some(display)),
        None => (default_place(cx), None),
    };
    let opts = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        display_id,
        titlebar: None,
        kind: WindowKind::PopUp,
        is_resizable: false,
        is_minimizable: false,
        inactive_frame_interval: None,
        low_power_frame_interval: None,
        ..Default::default()
    };
    let res = gpui_kit::open_window(opts, cx, |window, cx| {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        cx.new(|cx| MiniView::new(focus, window, cx))
    });
    match res {
        Ok((mini, _)) => {
            // set before hiding: the main window reads it to keep playing
            cx.set_global(MiniWindow(Some(Open { mini: mini.into(), main, main_hwnd })));
            native::hide(main_hwnd);
            #[cfg(not(windows))]
            let _ = main.update(cx, |_, window, _| window.minimize_window());
        }
        Err(e) => toast(cx, crate::ui::friendly_error(&e.to_string())),
    }
}

/// Back to the full window. Does nothing when the card isn't up.
pub fn expand(cx: &mut App) {
    let Some(open) = current(cx) else { return };
    cx.set_global(MiniWindow(None));
    native::show(open.main_hwnd);
    cx.defer(move |cx| {
        let _ = open.mini.update(cx, |_, window, _| window.remove_window());
        let _ = open.main.update(cx, |_, window, cx| {
            crate::ui::app::restore_window(window);
            window.activate_window();
            cx.refresh_windows();
        });
    });
}

/// The card's close button: closes the app the way the main window's close
/// button does (to the tray, when that setting is on).
fn close_app(cx: &mut App) {
    let Some(open) = current(cx) else { return };
    cx.set_global(MiniWindow(None));
    native::request_close(open.main_hwnd);
    cx.defer(move |cx| {
        let _ = open.mini.update(cx, |_, window, _| window.remove_window());
        #[cfg(not(windows))]
        let _ = open.main.update(cx, |_, window, _| window.remove_window());
    });
}

/// The card was closed some other way (Alt+F4): bring the main window back.
pub fn window_closed(id: WindowId, cx: &mut App) {
    if handle(cx).is_some_and(|h| h.window_id() == id) {
        expand(cx);
    }
}

pub struct MiniView {
    focus: FocusHandle,
    queue_open: bool,
    pinned: bool,
    /// The corner being dragged to zoom: (left, top).
    zooming: Option<(bool, bool)>,
    /// The pending save of where the card is.
    saving: Option<Task<()>>,
    /// Where the seek line is, to turn a click into a position.
    track: Rc<Cell<Option<Bounds<Pixels>>>>,
    _subs: Vec<Subscription>,
}

impl MiniView {
    fn new(focus: FocusHandle, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let subs = vec![
            cx.observe(&player(cx), |_, _, cx| cx.notify()),
            // saved a moment after a drag stops: writing to the database on every
            // step of one made moving and zooming stutter
            cx.observe_window_bounds(window, |this: &mut Self, window, cx| {
                this.saving = Some(cx.spawn_in(window, async move |_, cx| {
                    cx.background_executor().timer(std::time::Duration::from_millis(300)).await;
                    let _ = cx.update(|window, cx| save_place(window, cx));
                }));
            }),
        ];
        MiniView { focus, queue_open: false, pinned: true, zooming: None, saving: None, track: Rc::default(), _subs: subs }
    }

    fn toggle_queue(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.queue_open = !self.queue_open;
        let extra = if self.queue_open { QUEUE_HEIGHT } else { 0. };
        let k = zoom_of(window);
        native::grow(window, HEIGHT * k, extra * k);
        cx.notify();
    }

    fn on_key(&mut self, ev: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let m = &ev.keystroke.modifiers;
        let k = crate::ui::app::shortcut_key(&ev.keystroke.key);
        if m.control && k == "m" {
            expand(cx);
        } else if k == "space" && !ev.is_held {
            player(cx).update(cx, |p, cx| p.toggle_pause_with_feedback(cx));
        } else {
            return;
        }
        cx.stop_propagation();
    }
}

/// How big the card is, against its first size.
fn zoom_of(window: &Window) -> f32 {
    (f32::from(window.viewport_size().width) / WIDTH).clamp(MIN_ZOOM, MAX_ZOOM)
}

/// Moves to the next or previous video. The main window does it, as it opens
/// the watch page of what plays.
fn step(next: bool, cx: &mut App) {
    let Some(open) = current(cx) else { return };
    cx.defer(move |cx| {
        let _ = open.main.update(cx, |_, window, cx| {
            if next {
                crate::ui::app::play_next(window, cx);
            } else {
                crate::ui::app::play_previous(window, cx);
            }
        });
    });
}

fn button(zoom: f32, id: &'static str, name: &'static str, size: Pixels, color: Hsla) -> Stateful<Div> {
    div()
        .id(id)
        // a press on a button must not drag the card
        .occlude()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(size + px(12. * zoom))
        .rounded_full()
        .cursor_pointer()
        .hover(|s| s.bg(hsla(0., 0., 1., 0.14)))
        .child(icon(name).size(size).text_color(color))
}

impl Render for MiniView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = pal(cx);
        let k = zoom_of(window);
        let z = |v: f32| px(v * k);
        let white = hsla(0., 0., 1., 1.);
        let grey = hsla(0., 0., 1., 0.65);
        let pl = player(cx).read(cx);
        let video = pl.video.as_ref().map(|v| (v.id.clone(), v.title.clone(), v.channel_name.clone()));
        let paused = pl.paused;
        let muted = pl.muted || pl.volume < 1.;
        let frac = if pl.duration > 0. { (pl.time / pl.duration).clamp(0., 1.) as f32 } else { 0. };
        let queue_pos = pl.queue_pos;
        let queue: Vec<(SharedString, SharedString)> = if self.queue_open {
            pl.queue.iter().map(|v| (v.title.clone().into(), v.channel_name.clone().into())).collect()
        } else {
            Vec::new()
        };
        let (id, title, channel) = video.unwrap_or_default();
        let rating = crate::store::rating(&id);
        let rate = |element: &'static str, name: &'static str, filled: &'static str, value: i8| {
            let id = id.clone();
            let on = rating == value;
            button(k, element, if on { filled } else { name }, z(18.), if on { white } else { grey }).on_click(cx.listener(move |_, _, _, cx| {
                crate::ui::pages::watch::set_rating(&id, if on { 0 } else { value }, cx);
                cx.notify();
            }))
        };

        let controls = div()
            .flex()
            .items_center()
            .justify_between()
            .child(rate("mini-like", "thumbs-up", "thumbs-up-fill", 1))
            .child(rate("mini-dislike", "thumbs-down", "thumbs-down-fill", -1))
            .child(button(k, "mini-prev", "skip-back", z(20.), white).on_click(|_, _, cx| step(false, cx)))
            .child(
                div()
                    .id("mini-play")
                    .occlude()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(z(36.))
                    .rounded_full()
                    .bg(white)
                    .cursor_pointer()
                    .child(icon(if paused { "play-fill" } else { "pause-fill" }).size(z(18.)).text_color(black()))
                    .on_click(|_, _, cx| player(cx).update(cx, |p, cx| p.toggle_pause_with_feedback(cx))),
            )
            .child(button(k, "mini-next", "skip-forward", z(20.), white).on_click(|_, _, cx| step(true, cx)))
            .child(button(k, "mini-mute", if muted { "volume-x" } else { "volume-2" }, z(18.), grey).on_click(|_, _, cx| {
                player(cx).update(cx, |p, cx| {
                    p.toggle_mute();
                    cx.notify();
                })
            }));

        let card = div()
            .flex()
            .flex_none()
            .h(z(HEIGHT - 3.))
            .p(z(12.))
            .gap(z(12.))
            .child(div().size(z(84.)).flex_none().rounded_md().overflow_hidden().bg(p.surface2).when(!id.is_empty(), |d| d.child(crate::ui::music::cover(&id, z(6.)))))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .child(div().text_size(z(14.)).line_height(z(20.)).font_weight(FontWeight::BOLD).text_color(white).truncate().child(title))
                            .child(div().text_size(z(12.)).line_height(z(16.)).text_color(grey).truncate().child(channel)),
                    )
                    .child(controls),
            );

        let track = self.track.clone();
        let seek = div()
            .id("mini-seek")
            .occlude()
            .absolute()
            .left_0()
            .right_0()
            .top(z(HEIGHT - 9.))
            .h(z(9.))
            .cursor_pointer()
            .child(canvas(move |b, _, _| track.set(Some(b)), |_, _, _, _| {}).absolute().size_full())
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .h(z(3.))
                    .bg(hsla(0., 0., 1., 0.25))
                    .child(div().h_full().w(relative(frac)).bg(p.accent)),
            )
            .on_mouse_down(MouseButton::Left, cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                let Some(b) = this.track.get() else { return };
                let f = (f32::from(ev.position.x - b.origin.x) / f32::from(b.size.width).max(1.)).clamp(0., 1.);
                player(cx).update(cx, |p, cx| {
                    let to = f as f64 * p.duration;
                    p.seek_interactive(to);
                    cx.notify();
                });
            }));

        let pinned = self.pinned;
        let toolbar = div()
            .absolute()
            .top(px(2.))
            .right(px(2.))
            // not group_hover: the buttons occlude the card, which would hide them
            // the moment the pointer reached one
            .when(!window.is_window_hovered(), |d| d.invisible())
            .flex()
            .gap_0p5()
            .p_0p5()
            .rounded_lg()
            .bg(hsla(0., 0., 0., 0.9))
            .child(button(k, "mini-queue", "list-music", z(16.), if self.queue_open { p.accent } else { white }).on_click(cx.listener(|this, _, window, cx| this.toggle_queue(window, cx))))
            .child(button(k, "mini-pin", if pinned { "pin" } else { "pin-off" }, z(16.), if pinned { white } else { grey }).on_click(cx.listener(|this, _, window, cx| {
                this.pinned = !this.pinned;
                native::set_topmost(window, this.pinned);
                cx.notify();
            })))
            .child(button(k, "mini-full", "maximize-2", z(16.), white).on_click(|_, _, cx| expand(cx)))
            .child(button(k, "mini-close", "x", z(16.), white).on_click(|_, _, cx| close_app(cx)));

        let list = self.queue_open.then(|| {
            div()
                .id("mini-up-next")
                .occlude()
                .h(z(QUEUE_HEIGHT))
                .w_full()
                .py(z(6.))
                .overflow_y_scroll()
                .children(queue.into_iter().enumerate().map(|(i, (title, channel))| {
                    div()
                        .id(("mini-row", i))
                        .flex()
                        .flex_col()
                        .justify_center()
                        .flex_none()
                        .h(z(QUEUE_ROW))
                        .px(z(12.))
                        .cursor_pointer()
                        .when(queue_pos == Some(i), |d| d.bg(hsla(0., 0., 1., 0.1)))
                        .hover(|s| s.bg(hsla(0., 0., 1., 0.14)))
                        .child(div().text_size(z(12.)).line_height(z(16.)).text_color(white).truncate().child(title))
                        .child(div().text_size(z(12.)).line_height(z(16.)).text_color(grey).truncate().child(channel))
                        .on_click(move |_, _, cx| player(cx).update(cx, |p, cx| p.play_queue_index(i, cx)))
                }))
        });

        let grip = |name: &'static str, left: bool, top: bool| {
            div()
                .id(name)
                .occlude()
                .absolute()
                .size(px(16.))
                .map(|d| if left { d.left_0() } else { d.right_0() })
                .map(|d| if top { d.top_0() } else { d.bottom_0() })
                .cursor(if left == top { CursorStyle::ResizeUpLeftDownRight } else { CursorStyle::ResizeUpRightDownLeft })
                .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| {
                    this.zooming = Some((left, top));
                    cx.notify();
                }))
        };
        let grips = [grip("mini-zoom-tl", true, true), grip("mini-zoom-bl", true, false), grip("mini-zoom-br", false, false)];
        // while a corner is dragged, follow the pointer also outside the card
        let zoom_drag = self.zooming.map(|(left, top)| {
            let view = cx.entity().downgrade();
            let height = HEIGHT + if self.queue_open { QUEUE_HEIGHT } else { 0. };
            canvas(
                |_, _, _| (),
                move |_, _, window, _| {
                    let moved = view.clone();
                    window.on_mouse_event(move |ev: &MouseMoveEvent, phase, window, cx| {
                        if !phase.capture() {
                            return;
                        }
                        if ev.pressed_button == Some(MouseButton::Left) {
                            native::zoom_to_pointer(window, left, top, WIDTH, height, (MIN_ZOOM, MAX_ZOOM));
                        } else {
                            let _ = moved.update(cx, |this, cx| {
                                this.zooming = None;
                                cx.notify();
                            });
                        }
                    });
                    let released = view.clone();
                    window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                        if phase.capture() {
                            let _ = released.update(cx, |this, cx| {
                                this.zooming = None;
                                cx.notify();
                            });
                        }
                    });
                },
            )
            .absolute()
            .size_0()
        });

        div()
            .id("mini")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .font_family(".SystemUIFont")
            .bg(rgb(0x1c1c1f))
            .on_scroll(|ev, _, cx| crate::ui::music::scroll_volume(ev, cx))
            // behind everything: drag the card by it anywhere on screen. Only the
            // expand button (or Ctrl+M) goes back to the full window.
            .child(div().id("mini-drag").absolute().size_full().on_mouse_down(MouseButton::Left, |_, window, _| {
                crate::ui::pip::begin_window_move(window);
            }))
            .child(card)
            .child(seek)
            .children(list)
            .child(toolbar)
            .children(grips)
            .children(zoom_drag)
    }
}
