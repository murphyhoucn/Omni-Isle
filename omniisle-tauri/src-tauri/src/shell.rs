/// Opens a file, folder or URL with the user's default handler.
///
/// Uses `ShellExecuteW` directly instead of `cmd /c start`, so paths and URLs
/// containing `&`, `^`, `|` or quotes cannot be interpreted as shell syntax.
pub(crate) fn open_target(target: &str) -> Result<(), String> {
  #[cfg(target_os = "windows")]
  {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let operation: Vec<u16> = "open\0".encode_utf16().collect();
    let file: Vec<u16> = target.encode_utf16().chain(std::iter::once(0)).collect();

    let result = unsafe {
      ShellExecuteW(
        std::ptr::null_mut(),
        operation.as_ptr(),
        file.as_ptr(),
        std::ptr::null(),
        std::ptr::null(),
        SW_SHOWNORMAL,
      )
    };

    // ShellExecuteW returns a value > 32 on success.
    if result as isize <= 32 {
      return Err(format!(
        "系统未能打开目标（ShellExecuteW 返回 {}）: {}",
        result as isize, target
      ));
    }
    return Ok(());
  }

  #[cfg(not(target_os = "windows"))]
  {
    let _ = target;
    Err("当前平台暂不支持打开目标".to_string())
  }
}
