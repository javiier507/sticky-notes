//! Small winit boundary for desktop-only capabilities not exposed by Slint.

use slint::winit_030::{WinitWindowAccessor, winit};
use slint::{LogicalSize, PhysicalPosition, Window};

use crate::layout::{Rect, Screen};

/// Prefer X11/XWayland on Linux: Wayland deliberately has no portable absolute
/// positioning or always-on-top API. Never pretend those requests succeeded.
pub fn initialize() -> Result<bool, slint::PlatformError> {
    let selector = slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("software".into());
    #[cfg(target_os = "linux")]
    {
        use winit::platform::{wayland::EventLoopBuilderExtWayland, x11::EventLoopBuilderExtX11};
        let requested =
            std::env::var("STICKY_NOTES_WINDOW_SYSTEM").unwrap_or_else(|_| "auto".into());
        let has_x11 = std::env::var_os("DISPLAY").is_some_and(|v| !v.is_empty());
        let x11 = match requested.as_str() {
            "auto" => has_x11,
            "x11" => true,
            "wayland" => false,
            _ => return Err("STICKY_NOTES_WINDOW_SYSTEM must be auto, x11, or wayland".into()),
        };
        let mut builder =
            winit::event_loop::EventLoop::<slint::winit_030::SlintEvent>::with_user_event();
        if x11 {
            builder.with_x11();
        } else {
            builder.with_wayland();
        }
        selector.with_winit_event_loop_builder(builder).select()?;
        if !x11 {
            crate::logging::warning(
                "Native Wayland controls note positions and cannot honor always-on-top. Use XWayland for both features.",
            );
        }
        Ok(x11)
    }
    #[cfg(not(target_os = "linux"))]
    {
        selector.select()?;
        Ok(true)
    }
}

pub fn screens(window: &Window) -> Vec<Screen> {
    window
        .with_winit_window(|native| {
            let primary = native.primary_monitor();
            let mut monitors: Vec<_> = native.available_monitors().collect();
            monitors.sort_by_key(|m| Some(m) != primary.as_ref());
            monitors
                .into_iter()
                .map(|m| {
                    let p = m.position();
                    let s = m.size();
                    Screen {
                        bounds: Rect {
                            x: p.x as f32,
                            y: p.y as f32,
                            width: s.width as f32,
                            height: s.height as f32,
                        },
                        scale: m.scale_factor() as f32,
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn apply_geometry(window: &Window, rect: Rect, position_supported: bool) {
    window.set_size(LogicalSize::new(rect.width, rect.height));
    if position_supported {
        window.set_position(PhysicalPosition::new(
            rect.x.round() as i32,
            rect.y.round() as i32,
        ));
    }
}

/// Position is optional: a Wayland surface's apparent (0,0) is not a real
/// desktop location and must never overwrite the last known coordinates.
pub struct DesktopGeometry {
    pub position: Option<(f32, f32)>,
    pub width: f32,
    pub height: f32,
}

pub fn geometry(window: &Window) -> Option<DesktopGeometry> {
    window.with_winit_window(|native| {
        let position = native
            .outer_position()
            .ok()
            .map(|p| (p.x as f32, p.y as f32));
        let size = native.inner_size().to_logical::<f32>(native.scale_factor());
        DesktopGeometry {
            position,
            width: size.width,
            height: size.height,
        }
    })
}

pub fn start_resize(window: &Window) -> bool {
    window
        .with_winit_window(|native| {
            native
                .drag_resize_window(winit::window::ResizeDirection::SouthEast)
                .is_ok()
        })
        .unwrap_or(false)
}

pub fn set_pinned(window: &Window, pinned: bool) {
    window.with_winit_window(|native| {
        native.set_window_level(if pinned {
            winit::window::WindowLevel::AlwaysOnTop
        } else {
            winit::window::WindowLevel::Normal
        })
    });
}

pub fn focus(window: &Window) {
    window.set_minimized(false);
    window.with_winit_window(|native| native.focus_window());
}
