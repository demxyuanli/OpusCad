//! Platform-specific window handles, native dialogs, and folder opening.

#[cfg(target_os = "windows")]
pub fn viewport_parent_handle(app: &tauri::AppHandle) -> Result<isize, String> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use tauri::Manager;

    let window = app
        .get_webview_window("main")
        .ok_or_else(|| "main window not found".to_string())?;
    let handle = window
        .window_handle()
        .map_err(|err| format!("failed to get window handle: {err}"))?;
    match handle.as_raw() {
        RawWindowHandle::Win32(handle) => Ok(handle.hwnd.get()),
        _ => Err("unsupported window handle for viewport".to_string()),
    }
}

#[cfg(not(target_os = "windows"))]
pub fn viewport_parent_handle(_app: &tauri::AppHandle) -> Result<isize, String> {
    Err("native embedded viewport is only supported on Windows".to_string())
}

#[cfg(target_os = "windows")]
const DIALOG_FILTER: &str =
    "STEP / BREP models\0*.step;*.stp;*.brep\0STEP models\0*.step;*.stp\0BREP models\0*.brep\0All files\0*.*\0\0";

#[cfg(target_os = "windows")]
pub fn open_file_dialog(owner: isize) -> Result<Option<std::path::PathBuf>, String> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Controls::Dialogs::{
        CommDlgExtendedError, GetOpenFileNameW, OPENFILENAMEW, OFN_FILEMUSTEXIST,
        OFN_HIDEREADONLY, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST,
    };

    let filter: Vec<u16> = DIALOG_FILTER.encode_utf16().collect();
    let title: Vec<u16> = "Import CAD file\0".encode_utf16().collect();
    let mut buffer = vec![0u16; 32768];
    let mut ofn = OPENFILENAMEW::default();
    ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    ofn.hwndOwner = HWND(owner as *mut core::ffi::c_void);
    ofn.lpstrFilter = PCWSTR(filter.as_ptr());
    ofn.nFilterIndex = 1;
    ofn.lpstrFile = windows::core::PWSTR(buffer.as_mut_ptr());
    ofn.nMaxFile = buffer.len() as u32;
    ofn.lpstrTitle = PCWSTR(title.as_ptr());
    ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_HIDEREADONLY;

    let selected = unsafe { GetOpenFileNameW(&mut ofn) };
    if selected.as_bool() {
        let len = buffer.iter().position(|value| *value == 0).unwrap_or(0);
        if len == 0 {
            return Ok(None);
        }
        return Ok(Some(std::path::PathBuf::from(OsString::from_wide(
            &buffer[..len],
        ))));
    }
    let code = unsafe { CommDlgExtendedError() };
    if code.0 == 0 {
        Ok(None)
    } else {
        Err(format!(
            "file dialog failed with error code 0x{:X}",
            code.0
        ))
    }
}

#[cfg(not(target_os = "windows"))]
pub fn open_file_dialog(_owner: isize) -> Result<Option<std::path::PathBuf>, String> {
    Err("native file dialog is only supported on Windows".to_string())
}

#[cfg(target_os = "windows")]
pub fn open_folder(target: &std::path::Path) -> Result<(), String> {
    std::process::Command::new("explorer")
        .arg(target)
        .spawn()
        .map_err(|err| format!("failed to open sandbox folder: {err}"))?;
    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub fn open_folder(_target: &std::path::Path) -> Result<(), String> {
    Err("opening the sandbox folder is only supported on Windows".to_string())
}
