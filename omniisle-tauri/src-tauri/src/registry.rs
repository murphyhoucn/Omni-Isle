#[cfg(target_os = "windows")]
use winreg::enums::HKEY_CURRENT_USER;
#[cfg(target_os = "windows")]
use winreg::RegKey;

#[cfg(target_os = "windows")]
use crate::catalog::{normalize_script_id, ScriptMenuItem};
#[cfg(target_os = "windows")]
use crate::config::load_or_init_app_config;
#[cfg(target_os = "windows")]
use crate::logging::write_log;

/// Registers the app to start with Windows. The `--silent` flag keeps the
/// island in the tray on login instead of opening it over the desktop.
#[cfg(target_os = "windows")]
pub(crate) fn apply_auto_start(enabled: bool) -> Result<(), String> {
  let hkcu = RegKey::predef(HKEY_CURRENT_USER);
  let run_path = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
  let (run_key, _) = hkcu
    .create_subkey(run_path)
    .map_err(|e| format!("打开启动项注册表失败: {e}"))?;

  if enabled {
    let exe = std::env::current_exe().map_err(|e| format!("读取当前程序路径失败: {e}"))?;
    let value = format!("\"{}\" --silent", exe.to_string_lossy());
    run_key
      .set_value("OmniIsle", &value)
      .map_err(|e| format!("写入开机启动失败: {e}"))?;
    let _ = run_key.delete_value("app");
    let _ = run_key.delete_value("omniisle-tauri");
  } else {
    let _ = run_key.delete_value("OmniIsle");
    let _ = run_key.delete_value("app");
    let _ = run_key.delete_value("omniisle-tauri");
  }

  Ok(())
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn apply_auto_start(_enabled: bool) -> Result<(), String> {
  Err("当前平台不支持开机自启动".to_string())
}

#[cfg(target_os = "windows")]
fn create_context_menu_root(
  hkcu: &RegKey,
  base_path: &str,
  target_placeholder: &str,
  exe: &str,
  scripts: &[ScriptMenuItem],
) -> Result<(), String> {
  let (menu_key, _) = hkcu
    .create_subkey(base_path)
    .map_err(|e| format!("创建右键菜单根节点失败: {e}"))?;
  menu_key
    .set_value("MUIVerb", &"OmniIsle")
    .map_err(|e| format!("写入 MUIVerb 失败: {e}"))?;
  menu_key
    .set_value("Icon", &exe)
    .map_err(|e| format!("写入图标失败: {e}"))?;
  menu_key
    .set_value("SubCommands", &"")
    .map_err(|e| format!("写入 SubCommands 失败: {e}"))?;

  let shell_path = format!("{}\\shell", base_path);
  let _ = hkcu
    .create_subkey(&shell_path)
    .map_err(|e| format!("创建 shell 子节点失败: {e}"))?;

  let mut used_ids: Vec<String> = Vec::new();

  for item in scripts {
    let mut script_id = normalize_script_id(&item.script);
    if script_id.is_empty() {
      script_id = "script".to_string();
    }

    let base = script_id.clone();
    let mut suffix = 2usize;
    while used_ids.iter().any(|x| x == &script_id) {
      script_id = format!("{}-{}", base, suffix);
      suffix += 1;
    }
    used_ids.push(script_id.clone());

    let action_path = format!("{}\\{}", shell_path, script_id);
    let (action_key, _) = hkcu
      .create_subkey(&action_path)
      .map_err(|e| format!("创建菜单项失败: {e}"))?;
    action_key
      .set_value("MUIVerb", &item.label)
      .map_err(|e| format!("写入菜单项名称失败: {e}"))?;

    let command_path = format!("{}\\command", action_path);
    let command = format!(
      "\"{}\" --run-script \"{}\" --target \"{}\"",
      exe, item.script, target_placeholder
    );
    let (command_key, _) = hkcu
      .create_subkey(&command_path)
      .map_err(|e| format!("创建命令项失败: {e}"))?;
    command_key
      .set_value("", &command)
      .map_err(|e| format!("写入命令失败: {e}"))?;
  }

  Ok(())
}

/// Installs or removes the Explorer context-menu entries. All four supported
/// locations (file, directory, directory background, desktop background) are
/// kept in sync so the menu behaves the same everywhere.
#[cfg(target_os = "windows")]
pub(crate) fn apply_context_menu(enabled: bool) -> Result<(), String> {
  let hkcu = RegKey::predef(HKEY_CURRENT_USER);
  let file_root = "Software\\Classes\\*\\shell\\OmniIsle";
  let dir_root = "Software\\Classes\\Directory\\shell\\OmniIsle";
  let dir_bg_root = "Software\\Classes\\Directory\\Background\\shell\\OmniIsle";
  let desktop_bg_root = "Software\\Classes\\DesktopBackground\\Shell\\OmniIsle";

  let _ = hkcu.delete_subkey_all(file_root);
  let _ = hkcu.delete_subkey_all(dir_root);
  let _ = hkcu.delete_subkey_all(dir_bg_root);
  let _ = hkcu.delete_subkey_all(desktop_bg_root);

  if !enabled {
    return Ok(());
  }

  let scripts = crate::catalog::load_script_catalog_from_file()?;
  let exe = std::env::current_exe()
    .map_err(|e| format!("读取当前程序路径失败: {e}"))?
    .to_string_lossy()
    .to_string();

  create_context_menu_root(&hkcu, file_root, "%1", &exe, &scripts)?;
  create_context_menu_root(&hkcu, dir_root, "%1", &exe, &scripts)?;
  create_context_menu_root(&hkcu, dir_bg_root, "%V", &exe, &scripts)?;
  create_context_menu_root(&hkcu, desktop_bg_root, "%V", &exe, &scripts)?;

  Ok(())
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn apply_context_menu(_enabled: bool) -> Result<(), String> {
  Err("当前平台不支持右键菜单集成".to_string())
}

#[cfg(target_os = "windows")]
pub(crate) fn refresh_context_menu_if_enabled() {
  if let Ok(config) = load_or_init_app_config() {
    if !config.system_integration.context_menu_enabled {
      return;
    }

    if let Err(err) = apply_context_menu(true) {
      write_log("ERROR", &format!("context menu refresh failed: {err}"));
    } else {
      write_log("INFO", "context menu refreshed from script catalog");
    }
  }
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn refresh_context_menu_if_enabled() {}
