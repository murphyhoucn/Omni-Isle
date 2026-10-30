use serde::Serialize;
use std::path::PathBuf;

use crate::catalog::{
  ensure_safe_script_name, save_script_catalog, script_template, sync_script_catalog_with_scripts_dir,
  ScriptMenuItem,
};
use crate::config::{
  ensure_env_config_at, load_or_init_app_config, load_or_init_env_config,
  normalize_idle_hide_seconds, save_app_config, save_env_config, EnvironmentConfig,
  SystemIntegrationConfig,
};
use crate::logging::write_log;
use crate::paths;
use crate::registry;
use crate::runner::{open_path_in_default_editor, run_script_blocking, ScriptRunResult};
use crate::startup::AppState;

#[derive(Serialize, Clone)]
pub(crate) struct DataDirectoryInfo {
  data_root: String,
  configs_dir: String,
  logs_dir: String,
  using_default: bool,
}

#[tauri::command]
pub(crate) fn take_startup_job(state: tauri::State<AppState>) -> Option<crate::startup::StartupJob> {
  let job = state.pop_startup_job();
  if let Some(found) = job.as_ref() {
    write_log(
      "INFO",
      &format!(
        "startup job consumed by frontend: {}{}",
        found.script,
        found
          .target_path
          .as_ref()
          .map(|target| format!(" target={target}"))
          .unwrap_or_default()
      ),
    );
  }
  job
}

#[tauri::command]
pub(crate) fn get_script_catalog() -> Result<Vec<ScriptMenuItem>, String> {
  let catalog = sync_script_catalog_with_scripts_dir()?;
  registry::refresh_context_menu_if_enabled();
  Ok(catalog)
}

#[tauri::command]
pub(crate) fn create_script_item(
  label: String,
  script_name: String,
) -> Result<Vec<ScriptMenuItem>, String> {
  ensure_safe_script_name(&script_name)?;

  let script_name = script_name.trim().to_string();
  let display_label = if label.trim().is_empty() {
    script_name.clone()
  } else {
    label.trim().to_string()
  };

  let mut catalog = sync_script_catalog_with_scripts_dir()?;
  if catalog.iter().any(|item| item.script == script_name) {
    return Err(format!("脚本已存在: {script_name}"));
  }

  let scripts_dir = paths::resolve_scripts_dir()?;
  let script_path = scripts_dir.join(&script_name);
  if script_path.exists() {
    return Err(format!("脚本文件已存在: {script_name}"));
  }

  std::fs::write(&script_path, script_template(&script_name))
    .map_err(|e| format!("创建脚本文件失败: {e}"))?;

  write_log("INFO", &format!("script created: {script_name}"));
  catalog.push(ScriptMenuItem {
    label: display_label,
    script: script_name,
  });
  save_script_catalog(&catalog)?;
  registry::refresh_context_menu_if_enabled();
  open_path_in_default_editor(&script_path)?;

  Ok(catalog)
}

#[tauri::command]
pub(crate) fn open_script_in_editor(script_name: String) -> Result<(), String> {
  ensure_safe_script_name(&script_name)?;
  let path = paths::resolve_script_path(script_name.trim())?;
  open_path_in_default_editor(&path)
}

#[tauri::command]
pub(crate) fn delete_script_item(script_name: String) -> Result<Vec<ScriptMenuItem>, String> {
  ensure_safe_script_name(&script_name)?;
  let script_name = script_name.trim().to_string();

  let mut catalog = sync_script_catalog_with_scripts_dir()?;
  let old_len = catalog.len();
  catalog.retain(|item| item.script != script_name);
  if catalog.len() == old_len {
    return Err("脚本不存在，无法删除".to_string());
  }

  save_script_catalog(&catalog)?;

  let scripts_dir = paths::resolve_scripts_dir()?;
  let script_path = scripts_dir.join(&script_name);
  if script_path.exists() {
    std::fs::remove_file(&script_path).map_err(|e| format!("删除脚本文件失败: {e}"))?;
  }

  registry::refresh_context_menu_if_enabled();
  write_log("INFO", &format!("script deleted: {script_name}"));
  Ok(catalog)
}

#[tauri::command]
pub(crate) fn get_system_integration_config() -> Result<SystemIntegrationConfig, String> {
  let mut config = load_or_init_app_config()?;
  let (data_root, _) = paths::resolve_active_data_root()?;
  let resolved = data_root.to_string_lossy().to_string();
  if config.system_integration.user_data_path != resolved {
    config.system_integration.user_data_path = resolved;
    save_app_config(&config)?;
  }
  Ok(config.system_integration)
}

#[tauri::command]
pub(crate) fn get_environment_configs() -> Result<Vec<EnvironmentConfig>, String> {
  load_or_init_env_config()
}

#[tauri::command]
pub(crate) fn get_idle_hide_seconds() -> Result<u32, String> {
  let config = load_or_init_app_config()?;
  Ok(config.idle_hide_seconds)
}

#[tauri::command]
pub(crate) fn set_idle_hide_seconds(idle_hide_seconds: u32) -> Result<u32, String> {
  let idle_hide_seconds = normalize_idle_hide_seconds(idle_hide_seconds)?;
  let mut config = load_or_init_app_config()?;
  config.idle_hide_seconds = idle_hide_seconds;
  save_app_config(&config)?;
  write_log(
    "INFO",
    &format!("idle hide seconds updated: {idle_hide_seconds}"),
  );
  Ok(idle_hide_seconds)
}

#[tauri::command]
pub(crate) fn set_environment_configs(
  environments: Vec<EnvironmentConfig>,
) -> Result<Vec<EnvironmentConfig>, String> {
  if environments.is_empty() {
    return Err("至少保留一个环境配置".to_string());
  }

  let mut cleaned = Vec::<EnvironmentConfig>::new();
  for item in environments {
    let name = item.name.trim().to_string();
    let executable_path = item.executable_path.trim().to_string();
    if name.is_empty() {
      continue;
    }
    cleaned.push(EnvironmentConfig {
      name,
      executable_path,
    });
  }

  if cleaned.is_empty() {
    return Err("环境配置不能为空".to_string());
  }

  save_env_config(&cleaned)?;

  write_log(
    "INFO",
    &format!("environments saved ({} entries)", cleaned.len()),
  );
  Ok(cleaned)
}

fn data_directory_info() -> Result<DataDirectoryInfo, String> {
  let (data_root, using_default) = paths::resolve_active_data_root()?;
  let configs_dir = paths::resolve_configs_dir()?;
  let _ = paths::ensure_scripts_seed_at(&data_root)?;
  let _ = load_or_init_env_config()?;
  let logs_dir = paths::ensure_logs_dir_at(&data_root)?;
  let _ = paths::ensure_tmp_dir_at(&data_root)?;
  Ok(DataDirectoryInfo {
    data_root: data_root.to_string_lossy().to_string(),
    configs_dir: configs_dir.to_string_lossy().to_string(),
    logs_dir: logs_dir.to_string_lossy().to_string(),
    using_default,
  })
}

#[tauri::command]
pub(crate) fn get_data_directory_info() -> Result<DataDirectoryInfo, String> {
  data_directory_info()
}

/// Switches the runtime data root and copies the user's scripts, logs, script
/// catalog and environment config into it. The pointer is only moved after the
/// copy succeeds, so a failed migration leaves the previous root active.
#[tauri::command]
pub(crate) fn set_data_directory_root(data_root: String) -> Result<DataDirectoryInfo, String> {
  let trimmed = data_root.trim();
  let (old_root, _) = paths::resolve_active_data_root()?;

  let (new_root, use_default_root) = if trimmed.is_empty() {
    (paths::local_data_root()?, true)
  } else {
    let mut resolved = PathBuf::from(trimmed);
    if !resolved.is_absolute() {
      let cwd = std::env::current_dir().map_err(|e| format!("读取当前目录失败: {e}"))?;
      resolved = cwd.join(resolved);
    }
    (resolved, false)
  };

  std::fs::create_dir_all(&new_root).map_err(|e| format!("创建数据目录失败: {e}"))?;

  paths::migrate_data_root(&old_root, &new_root)?;

  let _ = paths::ensure_scripts_seed_at(&new_root)?;
  let _ = ensure_env_config_at(&new_root, paths::resolve_seed_source_configs_dir().as_deref())?;
  let _ = paths::ensure_logs_dir_at(&new_root)?;
  let _ = paths::ensure_tmp_dir_at(&new_root)?;

  if use_default_root {
    paths::write_data_root_override(None)?;
  } else {
    paths::write_data_root_override(Some(&new_root))?;
  }

  let mut app_config = load_or_init_app_config()?;
  app_config.system_integration.user_data_path = new_root.to_string_lossy().to_string();
  save_app_config(&app_config)?;

  let info = data_directory_info()?;
  write_log(
    "INFO",
    &format!(
      "data directory set: {}{}",
      info.data_root,
      if info.using_default { " (default)" } else { "" }
    ),
  );
  Ok(info)
}

#[tauri::command]
pub(crate) fn pick_data_directory() -> Result<Option<String>, String> {
  #[cfg(target_os = "windows")]
  {
    let picked = rfd::FileDialog::new().pick_folder();
    return Ok(picked.map(|path| path.to_string_lossy().to_string()));
  }

  #[cfg(not(target_os = "windows"))]
  {
    Err("当前平台不支持该选择器".to_string())
  }
}

#[tauri::command]
pub(crate) fn open_url(url: String) -> Result<(), String> {
  let url = url.trim().to_string();
  if !url.starts_with("https://") && !url.starts_with("http://") {
    return Err("只允许打开 http/https 链接".to_string());
  }

  crate::shell::open_target(&url).map_err(|e| format!("打开链接失败: {e}"))
}

#[tauri::command]
pub(crate) fn open_user_data_folder() -> Result<String, String> {
  let (data_root, _) = paths::resolve_active_data_root()?;
  std::fs::create_dir_all(&data_root).map_err(|e| format!("创建用户数据目录失败: {e}"))?;

  let path = data_root.to_string_lossy().to_string();
  crate::shell::open_target(&path).map_err(|e| format!("打开用户数据目录失败: {e}"))?;
  write_log("INFO", &format!("data root folder opened: {path}"));
  Ok(path)
}

#[tauri::command]
pub(crate) fn open_logs_folder() -> Result<String, String> {
  let logs_dir = paths::resolve_logs_dir().ok_or_else(|| "无法解析 logs 文件夹路径".to_string())?;

  let path = logs_dir.to_string_lossy().to_string();
  crate::shell::open_target(&path).map_err(|e| format!("打开 logs 文件夹失败: {e}"))?;
  write_log("INFO", &format!("logs folder opened: {path}"));
  Ok(path)
}

#[tauri::command]
pub(crate) fn write_app_log(level: String, message: String) {
  let level = match level.to_uppercase().as_str() {
    "INFO" | "WARN" | "ERROR" | "RUN" => level.to_uppercase(),
    _ => "INFO".to_string(),
  };
  write_log(&level, &message);
}

#[tauri::command]
pub(crate) fn pick_environment_executable() -> Result<Option<String>, String> {
  #[cfg(target_os = "windows")]
  {
    // Prefer selecting the bin directory (e.g. MinGW/bin); fallback to selecting a concrete executable.
    if let Some(folder) = rfd::FileDialog::new().pick_folder() {
      return Ok(Some(folder.to_string_lossy().to_string()));
    }

    let picked = rfd::FileDialog::new().pick_file();
    return Ok(picked.map(|path| path.to_string_lossy().to_string()));
  }

  #[cfg(not(target_os = "windows"))]
  {
    Err("当前平台不支持该选择器".to_string())
  }
}

#[tauri::command]
pub(crate) fn set_system_integration_config(
  auto_start_enabled: bool,
  context_menu_enabled: bool,
) -> Result<SystemIntegrationConfig, String> {
  #[cfg(target_os = "windows")]
  {
    registry::apply_auto_start(auto_start_enabled)?;
    registry::apply_context_menu(context_menu_enabled)?;
  }

  #[cfg(not(target_os = "windows"))]
  {
    let _ = auto_start_enabled;
    let _ = context_menu_enabled;
    return Err("当前平台不支持系统集成设置".to_string());
  }

  let integration = SystemIntegrationConfig {
    auto_start_enabled,
    context_menu_enabled,
    user_data_path: paths::resolve_active_data_root()?
      .0
      .to_string_lossy()
      .to_string(),
  };
  let mut config = load_or_init_app_config()?;
  config.system_integration = integration.clone();
  save_app_config(&config)?;

  write_log(
    "INFO",
    &format!(
      "system integration: auto_start={auto_start_enabled} context_menu={context_menu_enabled}"
    ),
  );
  Ok(integration)
}

#[tauri::command]
pub(crate) async fn run_script(
  window: tauri::Window,
  script_name: String,
  target_path: Option<String>,
) -> Result<ScriptRunResult, String> {
  tauri::async_runtime::spawn_blocking(move || {
    run_script_blocking(&window, script_name, target_path)
  })
  .await
  .map_err(|e| format!("脚本执行任务失败: {e}"))?
}
