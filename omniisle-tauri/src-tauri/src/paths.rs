use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::catalog::ScriptConfigFile;
use crate::logging::write_log;

/// Cached result of `resolve_active_data_root`. The data root only changes through
/// `set_data_directory_root`, which invalidates the cache.
static ACTIVE_ROOT_CACHE: Mutex<Option<(PathBuf, bool)>> = Mutex::new(None);

pub(crate) fn default_user_data_path() -> String {
  #[cfg(target_os = "windows")]
  {
    if let Some(base) = std::env::var_os("LOCALAPPDATA") {
      return PathBuf::from(base).join("OmniIsle").to_string_lossy().to_string();
    }
  }

  #[cfg(not(target_os = "windows"))]
  {
    if let Some(home) = std::env::var_os("HOME") {
      return PathBuf::from(home).join(".omniisle").to_string_lossy().to_string();
    }
  }

  "OmniIsle".to_string()
}

pub(crate) fn local_data_root() -> Result<PathBuf, String> {
  #[cfg(target_os = "windows")]
  {
    let base = std::env::var_os("LOCALAPPDATA")
      .ok_or_else(|| "未找到 LOCALAPPDATA 环境变量".to_string())?;
    return Ok(PathBuf::from(base).join("OmniIsle"));
  }

  #[cfg(not(target_os = "windows"))]
  {
    let home = std::env::var_os("HOME")
      .ok_or_else(|| "未找到 HOME 环境变量".to_string())?;
    Ok(PathBuf::from(home).join(".omniisle"))
  }
}

pub(crate) fn local_settings_root() -> Result<PathBuf, String> {
  #[cfg(target_os = "windows")]
  {
    let base = std::env::var_os("USERPROFILE")
      .ok_or_else(|| "未找到 USERPROFILE 环境变量".to_string())?;
    return Ok(PathBuf::from(base).join(".omniisle"));
  }

  #[cfg(not(target_os = "windows"))]
  {
    let home = std::env::var_os("HOME")
      .ok_or_else(|| "未找到 HOME 环境变量".to_string())?;
    Ok(PathBuf::from(home).join(".omniisle"))
  }
}

fn data_root_pointer_path() -> Result<PathBuf, String> {
  Ok(local_data_root()?.join("data_root.txt"))
}

fn deprecated_settings_data_root_pointer_path() -> Result<PathBuf, String> {
  Ok(local_settings_root()?.join("data_root.txt"))
}

fn executable_data_root_pointer_path() -> Result<PathBuf, String> {
  let exe = std::env::current_exe().map_err(|e| format!("无法读取当前程序路径: {e}"))?;
  let exe_dir = exe
    .parent()
    .ok_or_else(|| "无法解析当前程序目录".to_string())?;
  Ok(exe_dir.join("omniisle_data_root.txt"))
}

fn read_data_root_override_from(path: &Path) -> Option<PathBuf> {
  let raw = std::fs::read_to_string(path).ok()?;
  let trimmed = raw.trim();
  if trimmed.is_empty() {
    return None;
  }
  Some(PathBuf::from(trimmed))
}

fn read_data_root_override() -> Option<PathBuf> {
  // Prefer the pointer located next to app executable; fallback to LocalAppData pointer.
  if let Ok(pointer) = executable_data_root_pointer_path() {
    if let Some(found) = read_data_root_override_from(&pointer) {
      return Some(found);
    }
  }

  if let Ok(pointer) = data_root_pointer_path() {
    if let Some(found) = read_data_root_override_from(&pointer) {
      return Some(found);
    }
  }

  if let Ok(pointer) = deprecated_settings_data_root_pointer_path() {
    if let Some(found) = read_data_root_override_from(&pointer) {
      let _ = write_data_root_override(Some(&found));
      let _ = std::fs::remove_file(pointer);
      return Some(found);
    }
  }

  None
}

pub(crate) fn write_data_root_override(path: Option<&Path>) -> Result<(), String> {
  // The pointer is the only source of truth for the active root, so any write
  // must drop the memoized value.
  invalidate_active_data_root_cache();

  let local_pointer = data_root_pointer_path()?;
  ensure_parent_dir(&local_pointer)?;
  match path {
    Some(value) => {
      std::fs::write(&local_pointer, value.to_string_lossy().to_string())
        .map_err(|e| format!("写入数据目录配置失败: {e}"))?;
    }
    None => {
      let _ = std::fs::remove_file(&local_pointer);
    }
  }

  // Remove deprecated pointer from settings directory so .omniisle only keeps app_configs.
  if let Ok(deprecated_pointer) = deprecated_settings_data_root_pointer_path() {
    let _ = std::fs::remove_file(&deprecated_pointer);
  }

  // Best-effort mirror pointer in executable directory so the app can self-discover
  // even when startup context differs. Ignore failures on protected install paths.
  if let Ok(exe_pointer) = executable_data_root_pointer_path() {
    match path {
      Some(value) => {
        if ensure_parent_dir(&exe_pointer).is_ok() {
          let _ = std::fs::write(&exe_pointer, value.to_string_lossy().to_string());
        }
      }
      None => {
        let _ = std::fs::remove_file(&exe_pointer);
      }
    }
  }
  Ok(())
}

pub(crate) fn resolve_active_data_root() -> Result<(PathBuf, bool), String> {
  if let Ok(guard) = ACTIVE_ROOT_CACHE.lock() {
    if let Some(cached) = guard.as_ref() {
      return Ok(cached.clone());
    }
  }

  let default_root = local_data_root()?;
  let resolved = match read_data_root_override() {
    Some(override_root) => (override_root, false),
    None => (default_root, true),
  };

  if let Ok(mut guard) = ACTIVE_ROOT_CACHE.lock() {
    *guard = Some(resolved.clone());
  }

  Ok(resolved)
}

fn invalidate_active_data_root_cache() {
  if let Ok(mut guard) = ACTIVE_ROOT_CACHE.lock() {
    *guard = None;
  }
}

pub(crate) fn ensure_parent_dir(path: &Path) -> Result<(), String> {
  if let Some(parent) = path.parent() {
    std::fs::create_dir_all(parent).map_err(|e| format!("创建目录失败: {e}"))?;
  }
  Ok(())
}

pub(crate) fn copy_dir_recursive(source: &Path, target: &Path) -> Result<(), String> {
  std::fs::create_dir_all(target).map_err(|e| format!("创建目录失败: {e}"))?;
  let entries = std::fs::read_dir(source).map_err(|e| format!("读取目录失败: {e}"))?;

  for entry in entries {
    let entry = entry.map_err(|e| format!("读取目录项失败: {e}"))?;
    let source_path = entry.path();
    let target_path = target.join(entry.file_name());
    if source_path.is_dir() {
      copy_dir_recursive(&source_path, &target_path)?;
    } else {
      if target_path.exists() {
        continue;
      }
      ensure_parent_dir(&target_path)?;
      std::fs::copy(&source_path, &target_path)
        .map_err(|e| format!("复制文件失败: {e}"))?;
    }
  }

  Ok(())
}

fn copy_file_if_missing(source: &Path, target: &Path) -> Result<(), String> {
  if !source.exists() || target.exists() {
    return Ok(());
  }
  ensure_parent_dir(target)?;
  std::fs::copy(source, target).map_err(|e| format!("复制文件失败: {e}"))?;
  Ok(())
}

/// Copies the user-managed parts of the runtime data directory to a new root.
/// Existing files in the target are never overwritten. The script catalog is
/// part of the user data too: losing it would silently reset custom labels.
pub(crate) fn migrate_data_root(old_root: &Path, new_root: &Path) -> Result<(), String> {
  if old_root == new_root {
    return Ok(());
  }

  // Scripts are user data: a partial copy would leave the new root missing
  // runnable scripts, so abort the switch instead of silently continuing.
  let scripts_root = old_root.join("scripts");
  if scripts_root.is_dir() {
    copy_dir_recursive(&scripts_root, &new_root.join("scripts"))
      .map_err(|e| format!("复制脚本目录到新数据目录失败: {e}"))?;
  }

  // Logs are diagnostic only; failing to copy them must not block the switch.
  let logs_root = old_root.join("logs");
  if logs_root.is_dir() {
    if let Err(err) = copy_dir_recursive(&logs_root, &new_root.join("logs")) {
      write_log("WARN", &format!("data root log copy skipped: {err}"));
    }
  }

  // These two files define the user's catalog and runtime configuration; failing
  // to copy them silently would lose data, so surface the error and keep the
  // previous data root active.
  copy_file_if_missing(
    &old_root.join("scripts_config.json"),
    &new_root.join("scripts_config.json"),
  )
  .map_err(|e| format!("复制脚本配置到新数据目录失败: {e}"))?;

  copy_file_if_missing(
    &old_root.join("env_config.json"),
    &new_root.join("env_config.json"),
  )
  .map_err(|e| format!("复制环境配置到新数据目录失败: {e}"))?;

  Ok(())
}

fn push_unique_path(paths: &mut Vec<PathBuf>, seen: &mut HashSet<PathBuf>, path: PathBuf) {
  if seen.insert(path.clone()) {
    paths.push(path);
  }
}

fn candidate_roots_from(start: &Path) -> Vec<PathBuf> {
  let mut roots = Vec::<PathBuf>::new();
  let mut seen = HashSet::<PathBuf>::new();
  push_unique_path(&mut roots, &mut seen, start.to_path_buf());
  if let Some(parent) = start.parent() {
    push_unique_path(&mut roots, &mut seen, parent.to_path_buf());
    if let Some(grand_parent) = parent.parent() {
      push_unique_path(&mut roots, &mut seen, grand_parent.to_path_buf());
    }
  }
  roots
}

fn workspace_candidate_roots() -> Result<Vec<PathBuf>, String> {
  // Release builds must not pick up a stray `dev-configs` directory from
  // whatever folder Explorer happened to launch us in. Development builds keep
  // the convenience of seeding from the repository workspace.
  if !cfg!(debug_assertions) {
    return Ok(Vec::new());
  }

  let cwd = std::env::current_dir().map_err(|e| format!("无法读取当前目录: {e}"))?;
  Ok(candidate_roots_from(&cwd))
}

fn executable_candidate_roots() -> Result<Vec<PathBuf>, String> {
  let exe = std::env::current_exe().map_err(|e| format!("无法读取当前程序路径: {e}"))?;
  let exe_dir = exe
    .parent()
    .ok_or_else(|| "无法解析当前程序目录".to_string())?;
  Ok(candidate_roots_from(exe_dir))
}

fn first_existing_configs_dir(roots: &[PathBuf]) -> Option<PathBuf> {
  for root in roots {
    let candidate = root.join("dev-configs");
    if candidate.exists() && candidate.is_dir() {
      return Some(candidate);
    }

    let legacy_candidate = root.join("configs");
    if legacy_candidate.exists() && legacy_candidate.is_dir() {
      return Some(legacy_candidate);
    }
  }

  None
}

fn first_existing_resource_configs_dir(roots: &[PathBuf]) -> Option<PathBuf> {
  for root in roots {
    let candidate = root.join("resources").join("dev-configs");
    if candidate.exists() && candidate.is_dir() {
      return Some(candidate);
    }

    let legacy_candidate = root.join("resources").join("configs");
    if legacy_candidate.exists() && legacy_candidate.is_dir() {
      return Some(legacy_candidate);
    }
  }

  None
}

fn first_existing_file(candidates: &[PathBuf]) -> Option<PathBuf> {
  candidates
    .iter()
    .find(|path| path.exists() && path.is_file())
    .cloned()
}

pub(crate) fn source_config_file(source_configs: &Path, names: &[&str]) -> Option<PathBuf> {
  let candidates: Vec<PathBuf> = names.iter().map(|name| source_configs.join(name)).collect();
  first_existing_file(&candidates)
}

pub(crate) fn resolve_seed_source_configs_dir() -> Option<PathBuf> {
  if let Ok(workspace_roots) = workspace_candidate_roots() {
    if let Some(configs) = first_existing_configs_dir(&workspace_roots) {
      return Some(configs);
    }
  }

  if let Ok(exe_roots) = executable_candidate_roots() {
    return first_existing_resource_configs_dir(&exe_roots)
      .or_else(|| first_existing_configs_dir(&exe_roots));
  }

  None
}

pub(crate) fn ensure_settings_seed(source_configs: Option<&Path>) -> Result<PathBuf, String> {
  let settings_root = local_settings_root()?;
  std::fs::create_dir_all(&settings_root).map_err(|e| format!("创建基础配置目录失败: {e}"))?;

  let app_config_path = settings_root.join("app_configs.json");

  if let Some(source_configs) = source_configs {
    let source_canonical = source_configs.canonicalize().ok();
    let target_canonical = settings_root.canonicalize().ok();
    let same_root = source_configs == settings_root
      || (source_canonical.is_some() && source_canonical == target_canonical);

    if !same_root {
      if !app_config_path.exists() {
        if let Some(source_app) = source_config_file(source_configs, &["app_jsons.json", "app_configs.json"]) {
          std::fs::copy(source_app, &app_config_path)
            .map_err(|e| format!("初始化 app_configs.json 失败: {e}"))?;
        }
      }
    }
  }

  if !app_config_path.exists() {
    let body = serde_json::to_string_pretty(&crate::config::default_app_config())
      .map_err(|e| format!("初始化应用配置失败: {e}"))?;
    std::fs::write(&app_config_path, body)
      .map_err(|e| format!("写入应用配置失败: {e}"))?;
  }

  Ok(settings_root)
}

pub(crate) fn ensure_scripts_seed_at(data_root: &Path) -> Result<PathBuf, String> {
  let runtime_scripts = data_root.join("scripts");
  std::fs::create_dir_all(&runtime_scripts).map_err(|e| format!("创建运行时脚本目录失败: {e}"))?;

  Ok(runtime_scripts)
}

pub(crate) fn resolve_scripts_dir() -> Result<PathBuf, String> {
  let (data_root, _) = resolve_active_data_root()?;
  ensure_scripts_seed_at(&data_root)
}

pub(crate) fn resolve_script_path(script_name: &str) -> Result<PathBuf, String> {
  let candidate = resolve_scripts_dir()?.join(script_name);
  if candidate.exists() {
    return Ok(candidate);
  }

  Err(format!("未找到脚本文件: {script_name}"))
}

pub(crate) fn resolve_script_config_path() -> Result<PathBuf, String> {
  let (data_root, _) = resolve_active_data_root()?;
  let path = data_root.join("scripts_config.json");
  ensure_parent_dir(&path)?;
  if !path.exists() {
    let seeded = resolve_seed_source_configs_dir().and_then(|source| {
      source_config_file(&source, &["scripts_configs.json", "scripts_config.json"])
    });

    if let Some(seed_path) = seeded {
      std::fs::copy(seed_path, &path).map_err(|e| format!("初始化脚本配置失败: {e}"))?;
    } else {
      let body = serde_json::to_string_pretty(&ScriptConfigFile { scripts: Vec::new() })
        .map_err(|e| format!("初始化脚本配置失败: {e}"))?;
      std::fs::write(&path, body).map_err(|e| format!("写入脚本配置失败: {e}"))?;
    }
  }
  Ok(path)
}

pub(crate) fn resolve_configs_dir() -> Result<PathBuf, String> {
  ensure_settings_seed(resolve_seed_source_configs_dir().as_deref())
}

pub(crate) fn resolve_app_config_path() -> Result<PathBuf, String> {
  Ok(resolve_configs_dir()?.join("app_configs.json"))
}

// ─── Runtime directories ─────────────────────────────────────────────────

pub(crate) fn ensure_logs_dir_at(data_root: &Path) -> Result<PathBuf, String> {
  let logs_dir = data_root.join("logs");
  std::fs::create_dir_all(&logs_dir).map_err(|e| format!("创建运行时 logs 目录失败: {e}"))?;
  Ok(logs_dir)
}

fn purge_tmp_entries_older_than(tmp_dir: &Path, max_age_days: u64) {
  let now = std::time::SystemTime::now();
  let max_age_secs = max_age_days.saturating_mul(24 * 60 * 60);
  let cutoff = now
    .checked_sub(std::time::Duration::from_secs(max_age_secs))
    .unwrap_or(now);

  fn walk(dir: &Path, cutoff: std::time::SystemTime) {
    let Ok(entries) = std::fs::read_dir(dir) else {
      return;
    };

    for entry in entries.flatten() {
      let path = entry.path();
      if path.is_dir() {
        walk(&path, cutoff);
        let _ = std::fs::remove_dir(&path);
        continue;
      }

      let stale = entry
        .metadata()
        .ok()
        .and_then(|meta| meta.modified().ok())
        .map(|modified| modified < cutoff)
        .unwrap_or(false);
      if stale {
        let _ = std::fs::remove_file(&path);
      }
    }
  }

  walk(tmp_dir, cutoff);
}

pub(crate) fn ensure_tmp_dir_at(data_root: &Path) -> Result<PathBuf, String> {
  let tmp_dir = data_root.join("tmp");
  std::fs::create_dir_all(&tmp_dir).map_err(|e| format!("创建运行时 tmp 目录失败: {e}"))?;
  purge_tmp_entries_older_than(&tmp_dir, 7);
  Ok(tmp_dir)
}

fn resolve_dev_template_tmp_dir() -> Option<PathBuf> {
  let roots = workspace_candidate_roots().ok()?;
  for root in roots {
    let dev_configs = root.join("dev-configs");
    if !dev_configs.exists() || !dev_configs.is_dir() {
      continue;
    }

    let tmp_dir = dev_configs.join("tmp");
    if std::fs::create_dir_all(&tmp_dir).is_ok() {
      purge_tmp_entries_older_than(&tmp_dir, 7);
      return Some(tmp_dir);
    }
  }

  None
}

pub(crate) fn resolve_tmp_dir() -> Result<PathBuf, String> {
  if let Some(dev_tmp_dir) = resolve_dev_template_tmp_dir() {
    return Ok(dev_tmp_dir);
  }

  let (data_root, _) = resolve_active_data_root()?;
  ensure_tmp_dir_at(&data_root)
}

pub(crate) fn resolve_logs_dir() -> Option<PathBuf> {
  if let Ok((data_root, _)) = resolve_active_data_root() {
    if let Ok(logs_dir) = ensure_logs_dir_at(&data_root) {
      return Some(logs_dir);
    }
  }

  None
}

#[cfg(test)]
mod tests {
  use super::*;

  fn temp_dir(label: &str) -> PathBuf {
    let unique = std::time::SystemTime::now()
      .duration_since(std::time::UNIX_EPOCH)
      .map(|d| d.as_nanos())
      .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
      "omniisle_test_{}_{}_{}",
      label,
      std::process::id(),
      unique
    ));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
  }

  #[test]
  fn migrate_copies_catalog_and_skips_existing_target_files() {
    let base = temp_dir("migrate");
    let old_root = base.join("old");
    let new_root = base.join("new");
    std::fs::create_dir_all(old_root.join("scripts")).expect("old scripts dir");
    std::fs::create_dir_all(&new_root).expect("new root");

    std::fs::write(old_root.join("scripts").join("hello.py"), "print('hi')\n")
      .expect("write script");
    std::fs::write(
      old_root.join("scripts_config.json"),
      r#"{"scripts":[{"label":"Hello","script":"hello.py"}]}"#,
    )
    .expect("write catalog");
    std::fs::write(old_root.join("env_config.json"), r#"{"environments":[]}"#)
      .expect("write env config");

    // A file already present in the target must win.
    std::fs::write(new_root.join("env_config.json"), r#"{"environments":[{"name":"KEEP","executable_path":""}]}"#)
      .expect("write target env config");

    migrate_data_root(&old_root, &new_root).expect("migrate");

    assert!(new_root.join("scripts").join("hello.py").exists());
    assert!(new_root.join("scripts_config.json").exists());
    let env_raw = std::fs::read_to_string(new_root.join("env_config.json")).expect("read env");
    assert!(env_raw.contains("KEEP"));

    let _ = std::fs::remove_dir_all(&base);
  }

  #[test]
  fn migrate_fails_when_catalog_copy_fails() {
    let base = temp_dir("migrate_fail");
    let old_root = base.join("old");
    let new_root = base.join("new");
    std::fs::create_dir_all(old_root.join("scripts_config.json")).expect("catalog dir as blocker");
    std::fs::create_dir_all(&new_root).expect("new root");

    let result = migrate_data_root(&old_root, &new_root);
    assert!(result.is_err(), "a directory where the catalog file should be must abort the migration");

    let _ = std::fs::remove_dir_all(&base);
  }

  #[test]
  fn migrate_fails_when_scripts_copy_fails() {
    let base = temp_dir("migrate_scripts_fail");
    let old_root = base.join("old");
    let new_root = base.join("new");
    std::fs::create_dir_all(old_root.join("scripts")).expect("old scripts dir");
    std::fs::write(old_root.join("scripts").join("hello.py"), "print('hi')\n")
      .expect("write script");
    std::fs::create_dir_all(&new_root).expect("new root");
    // A regular file where the target scripts directory should be makes the copy fail.
    std::fs::write(new_root.join("scripts"), "blocker").expect("blocking file");

    let result = migrate_data_root(&old_root, &new_root);
    assert!(result.is_err(), "a failed scripts copy must abort the migration");

    let _ = std::fs::remove_dir_all(&base);
  }

  #[test]
  fn copy_dir_recursive_does_not_overwrite_existing_files() {
    let base = temp_dir("copy");
    let source = base.join("source");
    let target = base.join("target");
    std::fs::create_dir_all(&source).expect("source");
    std::fs::create_dir_all(&target).expect("target");
    std::fs::write(source.join("a.txt"), "new").expect("write source");
    std::fs::write(target.join("a.txt"), "old").expect("write target");

    copy_dir_recursive(&source, &target).expect("copy");
    assert_eq!(std::fs::read_to_string(target.join("a.txt")).expect("read"), "old");

    let _ = std::fs::remove_dir_all(&base);
  }
}
