use serde::{Deserialize, Serialize};
use std::path::Path;

use crate::paths::{self, resolve_seed_source_configs_dir};
use crate::util::strip_utf8_bom;

#[derive(Serialize, Deserialize, Clone)]
pub(crate) struct SystemIntegrationConfig {
  pub(crate) auto_start_enabled: bool,
  pub(crate) context_menu_enabled: bool,
  #[serde(default = "paths::default_user_data_path")]
  pub(crate) user_data_path: String,
}

#[derive(Serialize, Deserialize, Clone)]
pub(crate) struct EnvironmentConfig {
  pub(crate) name: String,
  pub(crate) executable_path: String,
}

#[derive(Serialize, Deserialize, Clone)]
pub(crate) struct AppConfigFile {
  #[serde(default = "default_system_integration")]
  pub(crate) system_integration: SystemIntegrationConfig,
  #[serde(default = "default_idle_hide_seconds")]
  pub(crate) idle_hide_seconds: u32,
  #[serde(default, rename = "environments", skip_serializing_if = "Vec::is_empty")]
  pub(crate) legacy_environments: Vec<EnvironmentConfig>,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct EnvConfigFile {
  #[serde(default = "default_environments")]
  pub(crate) environments: Vec<EnvironmentConfig>,
}

pub(crate) fn default_system_integration() -> SystemIntegrationConfig {
  SystemIntegrationConfig {
    auto_start_enabled: false,
    context_menu_enabled: false,
    user_data_path: paths::default_user_data_path(),
  }
}

pub(crate) fn default_environments() -> Vec<EnvironmentConfig> {
  vec![
    EnvironmentConfig {
      name: "PYTHON".to_string(),
      executable_path: "python".to_string(),
    },
    EnvironmentConfig {
      name: "NODE".to_string(),
      executable_path: "node".to_string(),
    },
    EnvironmentConfig {
      name: "GCC/G++".to_string(),
      executable_path: "gcc".to_string(),
    },
    EnvironmentConfig {
      name: "JAVA".to_string(),
      executable_path: "java".to_string(),
    },
  ]
}

pub(crate) fn default_app_config() -> AppConfigFile {
  AppConfigFile {
    system_integration: default_system_integration(),
    idle_hide_seconds: default_idle_hide_seconds(),
    legacy_environments: Vec::new(),
  }
}

pub(crate) fn default_idle_hide_seconds() -> u32 {
  60
}

pub(crate) fn normalize_idle_hide_seconds(seconds: u32) -> Result<u32, String> {
  match seconds {
    0 | 5 | 10 | 30 | 60 | 120 => Ok(seconds),
    _ => Err("自动隐藏时长仅支持 0/5/10/30/60/120 秒".to_string()),
  }
}

pub(crate) fn load_or_init_app_config() -> Result<AppConfigFile, String> {
  let config_path = paths::resolve_app_config_path()?;

  if !config_path.exists() {
    let initial = default_app_config();
    save_app_config(&initial)?;
    return Ok(initial);
  }

  let raw = std::fs::read_to_string(&config_path)
    .map_err(|e| format!("读取应用配置失败: {e}"))?;
  let mut parsed = serde_json::from_str::<AppConfigFile>(strip_utf8_bom(&raw))
    .map_err(|e| format!("解析应用配置失败: {e}"))?;

  if parsed.system_integration.user_data_path.trim().is_empty() {
    let (data_root, _) = paths::resolve_active_data_root()?;
    parsed.system_integration.user_data_path = data_root.to_string_lossy().to_string();
    save_app_config(&parsed)?;
  }

  Ok(parsed)
}

pub(crate) fn save_app_config(config: &AppConfigFile) -> Result<(), String> {
  let config_path = paths::resolve_app_config_path()?;
  let body =
    serde_json::to_string_pretty(config).map_err(|e| format!("序列化应用配置失败: {e}"))?;
  std::fs::write(&config_path, body).map_err(|e| format!("写入应用配置失败: {e}"))
}

pub(crate) fn ensure_env_config_at(
  data_root: &Path,
  source_configs: Option<&Path>,
) -> Result<Vec<EnvironmentConfig>, String> {
  let env_path = data_root.join("env_config.json");
  paths::ensure_parent_dir(&env_path)?;

  if !env_path.exists() {
    if let Some(source_configs) = source_configs {
      if let Some(source_env) = crate::paths::source_config_file(
        source_configs,
        &["env_configs.json", "env_config.json"],
      ) {
        std::fs::copy(&source_env, &env_path)
          .map_err(|e| format!("初始化 env_config.json 失败: {e}"))?;
      }
    }

    if env_path.exists() {
      // Seeded files may carry a UTF-8 BOM; keep the same tolerance as the
      // regular read path below.
      let raw = std::fs::read_to_string(&env_path)
        .map_err(|e| format!("读取环境配置失败: {e}"))?;
      let parsed = serde_json::from_str::<EnvConfigFile>(strip_utf8_bom(&raw))
        .map_err(|e| format!("解析环境配置失败: {e}"))?;
      if !parsed.environments.is_empty() {
        return Ok(parsed.environments);
      }
    }

    let app_config = load_or_init_app_config()?;
    let seed = if app_config.legacy_environments.is_empty() {
      default_environments()
    } else {
      app_config.legacy_environments.clone()
    };
    let body = serde_json::to_string_pretty(&EnvConfigFile {
      environments: seed.clone(),
    })
    .map_err(|e| format!("序列化环境配置失败: {e}"))?;
    std::fs::write(&env_path, body).map_err(|e| format!("写入环境配置失败: {e}"))?;
    return Ok(seed);
  }

  let raw = std::fs::read_to_string(&env_path)
    .map_err(|e| format!("读取环境配置失败: {e}"))?;
  let parsed = serde_json::from_str::<EnvConfigFile>(strip_utf8_bom(&raw))
    .map_err(|e| format!("解析环境配置失败: {e}"))?;

  if parsed.environments.is_empty() {
    let defaults = default_environments();
    let body = serde_json::to_string_pretty(&EnvConfigFile {
      environments: defaults.clone(),
    })
    .map_err(|e| format!("序列化环境配置失败: {e}"))?;
    std::fs::write(&env_path, body).map_err(|e| format!("写入环境配置失败: {e}"))?;
    return Ok(defaults);
  }

  Ok(parsed.environments)
}

pub(crate) fn load_or_init_env_config() -> Result<Vec<EnvironmentConfig>, String> {
  let (data_root, _) = paths::resolve_active_data_root()?;
  ensure_env_config_at(&data_root, resolve_seed_source_configs_dir().as_deref())
}

pub(crate) fn save_env_config(environments: &[EnvironmentConfig]) -> Result<(), String> {
  let (data_root, _) = paths::resolve_active_data_root()?;
  let env_path = data_root.join("env_config.json");
  paths::ensure_parent_dir(&env_path)?;
  let body = serde_json::to_string_pretty(&EnvConfigFile {
    environments: environments.to_vec(),
  })
  .map_err(|e| format!("序列化环境配置失败: {e}"))?;
  std::fs::write(&env_path, body).map_err(|e| format!("写入环境配置失败: {e}"))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn idle_hide_accepts_only_supported_values() {
    for value in [0, 5, 10, 30, 60, 120] {
      assert_eq!(normalize_idle_hide_seconds(value), Ok(value));
    }
    for value in [1, 15, 60 * 60] {
      assert!(normalize_idle_hide_seconds(value).is_err());
    }
  }

  #[test]
  fn default_app_config_is_side_effect_free() {
    let config = default_app_config();
    assert!(!config.system_integration.auto_start_enabled);
    assert!(!config.system_integration.context_menu_enabled);
    assert_eq!(config.idle_hide_seconds, 60);
  }
}
