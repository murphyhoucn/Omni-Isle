use tauri::Emitter;
use tauri::Manager;

use crate::logging::write_log;

#[cfg(target_os = "windows")]
use windows_sys::Win32::Foundation::{POINT, RECT};
#[cfg(target_os = "windows")]
use windows_sys::Win32::Graphics::Gdi::{
  GetMonitorInfoW, MonitorFromPoint, MONITOR_DEFAULTTONEAREST, MONITORINFO,
};
#[cfg(target_os = "windows")]
use windows_sys::Win32::UI::WindowsAndMessaging::{GetCursorPos, SetWindowPos, SWP_NOACTIVATE, SWP_NOZORDER};

/// Moves the island to the top center of the monitor that currently contains
/// the mouse cursor (used for tray clicks, single-instance activation and
/// normal startup). If anything fails, the existing Tauri placement is kept.
#[cfg(target_os = "windows")]
pub(crate) fn place_window_on_cursor_monitor_top_center(window: &tauri::WebviewWindow) {
  let mut cursor = POINT { x: 0, y: 0 };
  if unsafe { GetCursorPos(&mut cursor) } == 0 {
    return;
  }

  let monitor = unsafe { MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST) };
  if monitor.is_null() {
    return;
  }

  let mut info = MONITORINFO {
    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
    rcMonitor: RECT {
      left: 0,
      top: 0,
      right: 0,
      bottom: 0,
    },
    rcWork: RECT {
      left: 0,
      top: 0,
      right: 0,
      bottom: 0,
    },
    dwFlags: 0,
  };

  if unsafe { GetMonitorInfoW(monitor, &mut info as *mut MONITORINFO) } == 0 {
    return;
  }

  let width = window
    .outer_size()
    .ok()
    .map(|size| size.width as i32)
    .filter(|w| *w > 0)
    .unwrap_or(700);
  let top_gap = 8i32;
  let work = info.rcWork;
  let x = work.left + ((work.right - work.left - width) / 2);
  let y = work.top + top_gap;

  let _ = window.set_position(tauri::Position::Physical(tauri::PhysicalPosition { x, y }));
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn place_window_on_cursor_monitor_top_center(_window: &tauri::WebviewWindow) {}

/// Shows the window without asking the frontend to switch back to the island
/// view. Used at startup, where the frontend already begins in island mode.
pub(crate) fn reveal_main_window(app: &tauri::AppHandle) {
  if let Some(main_window) = app.get_webview_window("main") {
    place_window_on_cursor_monitor_top_center(&main_window);
    let _ = main_window.show();
    let _ = main_window.set_focus();
  }
}

/// Shows the window and tells the frontend to return to the island view.
/// Used by the tray and by secondary-instance activation.
pub(crate) fn show_main_window(app: &tauri::AppHandle) {
  if let Some(main_window) = app.get_webview_window("main") {
    place_window_on_cursor_monitor_top_center(&main_window);
    let _ = main_window.show();
    let _ = main_window.set_focus();
    let _ = main_window.emit("tray-show-island", ());
    write_log("INFO", "main window shown from tray");
  }
}

/// Resizes the window for the three frontend layouts. The window is resized
/// natively so the transparent island keeps its top-center anchor.
#[tauri::command]
pub(crate) fn sync_main_window_size(window: tauri::WebviewWindow, mode: String) {
  let (width, height) = match mode.as_str() {
    "collapsed" => (700.0, 80.0),
    "expanded" => (700.0, 380.0),
    "settings" => (700.0, 520.0),
    _ => (700.0, 520.0),
  };

  if let Ok(scale_factor) = window.scale_factor() {
    let physical_width = (width * scale_factor).round() as u32;
    let physical_height = (height * scale_factor).round() as u32;

    #[cfg(target_os = "windows")]
    if let Ok(hwnd) = window.hwnd() {
      unsafe {
        SetWindowPos(
          hwnd.0 as _,
          std::ptr::null_mut(),
          0,
          0,
          physical_width as i32,
          physical_height as i32,
          SWP_NOZORDER
            | SWP_NOACTIVATE
            | windows_sys::Win32::UI::WindowsAndMessaging::SWP_NOMOVE,
        );
      }
    }

    #[cfg(not(target_os = "windows"))]
    {
      let _ = window.set_size(tauri::PhysicalSize::new(physical_width, physical_height));
    }
  }
}
