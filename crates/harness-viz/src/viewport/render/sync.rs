//! Window rect application, view presets and status synchronization for the render thread.

use harness_cad::CadBuild;
use rc3d_engine_api::{Engine, ViewPreset};
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::window::Window;

use super::super::{set_string, PendingRect, SharedStatus};
use crate::cad;
use crate::display::display_mode_name;
use crate::scenes::SceneId;

pub(super) fn view_preset(view: &str) -> Option<ViewPreset> {
    match view {
        "top" => Some(ViewPreset::Top),
        "bottom" => Some(ViewPreset::Bottom),
        "front" => Some(ViewPreset::Front),
        "back" => Some(ViewPreset::Back),
        "left" => Some(ViewPreset::Left),
        "right" => Some(ViewPreset::Right),
        "iso" => Some(ViewPreset::Iso),
        _ => None,
    }
}

pub(super) fn sync_scene_status(shared: &SharedStatus, scene: SceneId, engine: &Engine) {
    set_string(&shared.scene, scene.as_str());
    set_string(&shared.scene_title, scene.title());
    set_string(&shared.scene_source, scene.source());
    let mode = engine
        .renderer
        .as_ref()
        .map(|renderer| renderer.display_mode())
        .unwrap_or_default();
    set_string(&shared.display_mode, display_mode_name(mode));
}

pub(super) fn sync_cad_status(shared: &SharedStatus, build: &CadBuild) {
    set_string(&shared.scene, &format!("cad_{}", build.kind));
    set_string(&shared.scene_title, &build.title);
    set_string(&shared.scene_source, &build.source);
    if let Ok(mut slot) = shared.cad.lock() {
        *slot = cad::status_from_build(build);
    }
}

pub(super) fn apply_window_rect(window: &Window, rect: PendingRect) {
    window.set_outer_position(PhysicalPosition::new(rect.x, rect.y));
    let width = rect.width.max(1);
    let height = rect.height.max(1);
    let _ = window.request_inner_size(PhysicalSize::new(width, height));
    window.set_visible(rect.visible);
    if rect.visible {
        raise_child_window(window);
    }
    window.request_redraw();
}

#[cfg(target_os = "windows")]
fn raise_child_window(window: &Window) {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, HWND_TOP, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW,
    };

    let Ok(handle) = window.window_handle() else {
        return;
    };
    if let RawWindowHandle::Win32(handle) = handle.as_raw() {
        let hwnd = HWND(handle.hwnd.get() as *mut std::ffi::c_void);
        unsafe {
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_TOP),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn raise_child_window(_window: &Window) {}
