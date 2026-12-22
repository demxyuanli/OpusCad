//! Platform-specific native window embedding helpers.

use winit::window::WindowAttributes;

#[cfg(target_os = "windows")]
pub fn attach_parent(
    attributes: WindowAttributes,
    parent_hwnd: isize,
) -> Result<WindowAttributes, String> {
    use std::num::NonZeroIsize;
    use winit::raw_window_handle::{RawWindowHandle, Win32WindowHandle};

    let parent = NonZeroIsize::new(parent_hwnd)
        .ok_or_else(|| "invalid parent window handle".to_string())?;
    let parent_handle = RawWindowHandle::Win32(Win32WindowHandle::new(parent));
    Ok(unsafe { attributes.with_parent_window(Some(parent_handle)) })
}

#[cfg(not(target_os = "windows"))]
pub fn attach_parent(
    _attributes: WindowAttributes,
    _parent_hwnd: isize,
) -> Result<WindowAttributes, String> {
    Err("embedded viewport window parenting is only supported on Windows".to_string())
}
