//! Window presentation requested by the active root tree.
use super::*;
use gpui_component::{Icon, IconName};
use std::sync::Weak;

/// Windows has no system buttons to move, so Hato draws macOS-style ones over the client area.
const DRAWN_BUTTONS: bool = cfg!(target_os = "windows");
const PLACED_BUTTONS: bool = cfg!(target_os = "macos") || DRAWN_BUTTONS;
/// Drawn buttons: a 12 px circle inside each 20 px click target, like AppKit's spacing.
const BUTTON_SIZE: f32 = 12.;
const BUTTON_CELL: f32 = 20.;
/// Window-drag grip after the buttons, which otherwise cover a collapsed rail's drag strip.
const GRIP_WIDTH: f32 = 24.;

pub(super) struct WindowChrome {
    owner: WindowId,
    hidden: bool,
    source: Option<Weak<Value>>,
    traffic_lights: Point<Pixels>,
    /// Requested window-button visibility (`trafficLights.hidden`).
    buttons: ButtonMode,
    /// Pointer is over the reveal zone around the buttons (`hidden: "hover"`).
    pointer_near: bool,
    /// Visibility last applied to AppKit.
    #[cfg(target_os = "macos")]
    buttons_hidden: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ButtonMode { Shown, Hidden, Hover }

/// Reveal zone for `hidden: "hover"`: the three buttons (about 52 px) plus a margin.
const REVEAL_WIDTH: f32 = 76.;
const REVEAL_HEIGHT: f32 = 30.;
const FULLSCREEN_EDGE: f32 = 3.;

impl WindowChrome {
    pub(super) fn new(window: &Window) -> Self {
        Self {
            owner: window.window_handle().window_id(),
            hidden: false,
            source: None,
            traffic_lights: default_traffic_lights(),
            buttons: ButtonMode::Shown,
            pointer_near: false,
            #[cfg(target_os = "macos")]
            buttons_hidden: false,
        }
    }

    pub(super) fn update(&mut self, tree: Option<&Arc<Value>>, window: &Window, _cx: &mut App) {
        let unchanged = match (self.source.as_ref(), tree) {
            (Some(previous), Some(tree)) => std::ptr::eq(previous.as_ptr(), Arc::as_ptr(tree)),
            (None, None) => true,
            _ => false,
        };
        if unchanged {
            #[cfg(target_os = "macos")]
            self.apply_buttons(window, _cx); // fullscreen changes re-render without a new tree
            return;
        }
        self.source = tree.map(Arc::downgrade);
        let descriptor = tree.and_then(|tree| find_descriptor(tree));
        self.hidden = descriptor.is_some_and(|value| value["titlebar"] == "hidden");
        let position = descriptor
            .filter(|_| self.hidden)
            .and_then(traffic_lights)
            .unwrap_or_else(default_traffic_lights);
        if self.traffic_lights != position {
            self.traffic_lights = position;
            // AppKit can lay out the titlebar synchronously. Finish the current render first.
            #[cfg(target_os = "macos")]
            window.defer(_cx, move |window, _| {
                window.set_traffic_light_position(position)
            });
        }
        self.buttons = match descriptor.filter(|_| self.hidden).map(|d| &d["trafficLights"]["hidden"]) {
            Some(Value::Bool(true)) => ButtonMode::Hidden,
            Some(Value::String(mode)) if mode == "hover" => ButtonMode::Hover,
            _ => ButtonMode::Shown,
        };
        #[cfg(target_os = "macos")]
        self.apply_buttons(window, _cx);
        #[cfg(not(target_os = "macos"))]
        let _ = window;
    }

    pub(super) fn tracks_pointer(&self, window: &Window) -> bool {
        (PLACED_BUTTONS && self.buttons == ButtonMode::Hover) || self.drawn_fullscreen(window)
    }

    /// Drawn buttons have no AppKit overlay in fullscreen; they appear from the top edge instead.
    fn drawn_fullscreen(&self, window: &Window) -> bool {
        DRAWN_BUTTONS && self.hides_titlebar(window) && window.is_fullscreen()
    }

    /// Hover mode: show the window buttons while the pointer is near them. Returns whether that changed.
    pub(super) fn pointer_moved(&mut self, position: Point<Pixels>, window: &Window, _cx: &mut App) -> bool {
        if !self.tracks_pointer(window) {
            return false;
        }
        let in_zone = position.x < self.traffic_lights.x + px(REVEAL_WIDTH) && position.y < self.traffic_lights.y + px(REVEAL_HEIGHT);
        // In fullscreen, content fills the button strip: reveal only from the edge, so it stays clickable.
        let near = in_zone && (self.pointer_near || !self.drawn_fullscreen(window) || position.y < px(FULLSCREEN_EDGE));
        if near == self.pointer_near {
            return false;
        }
        self.pointer_near = near;
        #[cfg(target_os = "macos")]
        self.apply_buttons(window, _cx);
        true
    }

    #[cfg(target_os = "macos")]
    fn apply_buttons(&mut self, window: &Window, cx: &mut App) {
        // Fullscreen shows AppKit's own titlebar overlay; never hide its buttons there.
        let hidden = !window.is_fullscreen() && match self.buttons {
            ButtonMode::Shown => false,
            ButtonMode::Hidden => true,
            ButtonMode::Hover => !self.pointer_near,
        };
        if hidden == self.buttons_hidden {
            return;
        }
        self.buttons_hidden = hidden;
        window.defer(cx, move |window, _| set_window_buttons_hidden(window, hidden));
    }

    pub(super) fn hides_titlebar(&self, window: &Window) -> bool {
        self.hidden && self.owner == window.window_handle().window_id()
    }

    /// The banner spans the client area. Keep it below the window buttons or a native caption strip.
    pub(super) fn security_banner_top(&self, window: &Window, height: Pixels) -> Pixels {
        use gpui_component::TITLE_BAR_HEIGHT;

        if window.is_fullscreen() {
            return px(0.);
        }
        if PLACED_BUTTONS && self.hides_titlebar(window) {
            let below_lights = self.traffic_lights.y + px(22.);
            // A moved group near the bottom leaves room at the top instead.
            return if below_lights + height <= window.viewport_size().height {
                below_lights
            } else if self.traffic_lights.y >= height {
                px(0.)
            } else {
                below_lights
            };
        }
        TITLE_BAR_HEIGHT
    }

    pub(super) fn caption_fallback(&self, window: &Window) -> Option<TitleBar> {
        let needs_client_controls = cfg!(target_os = "linux")
            && matches!(window.window_decorations(), Decorations::Client { .. });
        (needs_client_controls && self.hides_titlebar(window) && !window.is_fullscreen())
            .then(TitleBar::new)
    }

    /// macOS-style close/minimise/zoom buttons for a hidden titlebar on Windows. The control areas
    /// make the OS handle the clicks, so Snap Layouts and normal close handling keep working.
    pub(super) fn drawn_buttons(&self, window: &Window, cx: &App) -> Option<AnyElement> {
        let fullscreen = self.drawn_fullscreen(window);
        let shown = match self.buttons {
            _ if fullscreen => self.pointer_near,
            ButtonMode::Shown => true,
            ButtonMode::Hidden => false,
            ButtonMode::Hover => self.pointer_near,
        };
        if !DRAWN_BUTTONS || !shown || !self.hides_titlebar(window) {
            return None;
        }
        const GROUP: &str = "window-buttons";
        let active = window.is_window_active();
        let zoom = if fullscreen || window.is_maximized() { IconName::WindowRestore } else { IconName::WindowMaximize };
        let cells = [
            ("window-close", WindowControlArea::Close, IconName::WindowClose, 0xff5f57),
            ("window-minimize", WindowControlArea::Min, IconName::WindowMinimize, 0xfebc2e),
            ("window-zoom", WindowControlArea::Max, zoom, 0x28c840),
        ]
        .map(|(id, area, icon, color)| {
            let color: Hsla = rgb(color).into();
            div()
                .id(id)
                .size(px(BUTTON_CELL))
                .flex()
                .items_center()
                .justify_center()
                .window_control_area(area)
                // The OS reports no control areas in fullscreen, so handle clicks here.
                .when(fullscreen, |cell| cell.on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    match area {
                        WindowControlArea::Close => window.remove_window(),
                        WindowControlArea::Min => window.minimize_window(),
                        _ => window.toggle_fullscreen(),
                    }
                }))
                .child(
                    div()
                        .size(px(BUTTON_SIZE))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(if active { color } else { cx.theme().muted_foreground.opacity(0.35) })
                        .group_hover(GROUP, move |style| style.bg(color))
                        .child(
                            div()
                                .opacity(0.)
                                .group_hover(GROUP, |style| style.opacity(1.))
                                .child(Icon::new(icon).size(px(9.)).text_color(black().opacity(0.6))),
                        ),
                )
        });
        let inset = px((BUTTON_CELL - BUTTON_SIZE) / 2.);
        Some(
            h_flex()
                .id(GROUP)
                .group(GROUP)
                .absolute()
                .left(self.traffic_lights.x - inset)
                .top(self.traffic_lights.y - inset)
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| GlobalState::suppress_text_selection(cx))
                // Revealed buttons float over panel content, so give them a backing.
                .when(fullscreen || self.buttons == ButtonMode::Hover, |group| {
                    group.rounded(px(BUTTON_CELL / 2.)).bg(cx.theme().popover)
                })
                .children(cells)
                .child(div().id("window-grip").w(px(GRIP_WIDTH)).h(px(BUTTON_CELL)).window_control_area(WindowControlArea::Drag))
                .into_any_element(),
        )
    }
}

fn find_descriptor(node: &Value) -> Option<&Value> {
    if node["type"] == "theme" {
        return node["chrome"]["window"]
            .as_object()
            .map(|_| &node["chrome"]["window"]);
    }
    node["children"]
        .as_array()?
        .iter()
        .take(2000)
        .find_map(find_descriptor)
}

fn default_traffic_lights() -> Point<Pixels> {
    TitleBar::title_bar_options()
        .traffic_light_position
        .unwrap_or_default()
}

/// AppKit's close/minimise/zoom buttons; GPUI only positions them.
#[cfg(target_os = "macos")]
fn set_window_buttons_hidden(window: &Window, hidden: bool) {
    use objc2_app_kit::{NSView, NSWindowButton};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    let Ok(handle) = HasWindowHandle::window_handle(window) else { return };
    let RawWindowHandle::AppKit(appkit) = handle.as_raw() else { return };
    // SAFETY: GPUI's AppKit handle points at the window's live content NSView; we are on the main thread.
    let view: &NSView = unsafe { appkit.ns_view.cast::<NSView>().as_ref() };
    let Some(ns_window) = view.window() else { return };
    for kind in [NSWindowButton::NSWindowCloseButton, NSWindowButton::NSWindowMiniaturizeButton, NSWindowButton::NSWindowZoomButton] {
        if let Some(button) = ns_window.standardWindowButton(kind) {
            button.setHidden(hidden);
        }
    }
}

fn traffic_lights(descriptor: &Value) -> Option<Point<Pixels>> {
    let traffic = &descriptor["trafficLights"];
    let x = traffic["x"].as_f64()?;
    let y = traffic["y"].as_f64()?;
    Some(point(
        px(x.clamp(0., 4096.) as f32),
        px(y.clamp(0., 4096.) as f32),
    ))
}
