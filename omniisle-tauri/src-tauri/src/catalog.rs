use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::Path;

use crate::java;
use crate::paths;
use crate::util::strip_utf8_bom;

#[derive(Serialize, Deserialize, Clone)]
pub(crate) struct ScriptMenuItem {
  pub(crate) label: String,
  pub(crate) script: String,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct ScriptConfigFile {
  #[serde(default)]
  pub(crate) scripts: Vec<ScriptMenuItem>,
}

pub(crate) fn ensure_safe_script_name(script_name: &str) -> Result<(), String> {
  let name = script_name.trim();
  if name.is_empty() {
    return Err("脚本名不能为空".to_string());
  }
  if name.contains('/') || name.contains('\\') || name.contains("..") {
    return Err("脚本名不合法，不能包含路径信息".to_string());
  }
  if Path::new(name)
    .file_name()
    .and_then(|s| s.to_str())
    .unwrap_or("")
    != name
  {
    return Err("脚本名不合法".to_string());
  }
  Ok(())
}

pub(crate) fn normalize_script_id(script: &str) -> String {
  let stem = Path::new(script)
    .file_stem()
    .and_then(|s| s.to_str())
    .unwrap_or("script")
    .to_ascii_lowercase();

  let mut out = String::new();
  let mut last_dash = false;
  for ch in stem.chars() {
    let is_safe = ch.is_ascii_alphanumeric() || ch == '_' || ch == '-';
    if is_safe {
      out.push(ch);
      last_dash = false;
    } else if !last_dash {
      out.push('-');
      last_dash = true;
    }
  }

  out.trim_matches('-').to_string()
}

pub(crate) fn script_template(script_name: &str) -> String {
  let ext = Path::new(script_name)
    .extension()
    .and_then(|s| s.to_str())
    .unwrap_or("")
    .to_ascii_lowercase();

  let stem = Path::new(script_name)
    .file_stem()
    .and_then(|s| s.to_str())
    .unwrap_or("script");

  match ext.as_str() {
    "py" => "print(\"hello from OmniIsle python script\")\n".to_string(),
    "js" | "mjs" | "cjs" => "console.log('hello from OmniIsle node script')\n".to_string(),
    "java" => {
      let class_name = java::sanitize_class_name(stem);
      format!(
        "public class {} {{\n  public static void main(String[] args) {{\n    System.out.println(\"hello from OmniIsle java script\");\n  }}\n}}\n",
        class_name
      )
    }
    "c" => {
      "#include <stdio.h>\n\nint main(int argc, char** argv) {\n  printf(\"hello from OmniIsle c script\\n\");\n  return 0;\n}\n".to_string()
    }
    "cpp" | "cc" | "cxx" => {
      "#include <iostream>\n\nint main(int argc, char** argv) {\n  std::cout << \"hello from OmniIsle cpp script\" << std::endl;\n  return 0;\n}\n".to_string()
    }
    _ => String::new(),
  }
}

pub(crate) fn load_script_catalog_from_file() -> Result<Vec<ScriptMenuItem>, String> {
  let config_path = paths::resolve_script_config_path()?;
  let raw = std::fs::read_to_string(&config_path)
    .map_err(|e| format!("读取脚本配置失败: {e}"))?;
  let parsed: ScriptConfigFile =
    serde_json::from_str(strip_utf8_bom(&raw)).map_err(|e| format!("解析脚本配置失败: {e}"))?;

  let mut items = Vec::<ScriptMenuItem>::new();
  for item in parsed.scripts {
    let label = item.label.trim().to_string();
    let script = item.script.trim().to_string();
    if !label.is_empty() && !script.is_empty() {
      items.push(ScriptMenuItem { label, script });
    }
  }

  Ok(items)
}

pub(crate) fn save_script_catalog(items: &[ScriptMenuItem]) -> Result<(), String> {
  let config_path = paths::resolve_script_config_path()?;
  let body = serde_json::to_string_pretty(&ScriptConfigFile {
    scripts: items.to_vec(),
  })
  .map_err(|e| format!("序列化脚本配置失败: {e}"))?;
  std::fs::write(&config_path, body).map_err(|e| format!("写入脚本配置失败: {e}"))
}

pub(crate) fn sync_script_catalog_with_scripts_dir() -> Result<Vec<ScriptMenuItem>, String> {
  let scripts_dir = paths::resolve_scripts_dir()?;
  let config_path = paths::resolve_script_config_path()?;

  let mut catalog = if config_path.exists() {
    load_script_catalog_from_file().unwrap_or_default()
  } else {
    Vec::new()
  };

  let mut file_names = Vec::<String>::new();
  let entries = std::fs::read_dir(&scripts_dir).map_err(|e| format!("读取脚本目录失败: {e}"))?;
  for entry in entries {
    let entry = entry.map_err(|e| format!("读取脚本目录项失败: {e}"))?;
    let path = entry.path();
    if !path.is_file() {
      continue;
    }
    if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
      let script_name = name.trim().to_string();
      if !script_name.is_empty() {
        file_names.push(script_name);
      }
    }
  }

  file_names.sort();
  file_names.dedup();
  let existing: HashSet<String> = file_names.iter().cloned().collect();

  catalog.retain(|item| {
    let script = item.script.trim();
    let label = item.label.trim();
    !script.is_empty() && !label.is_empty() && existing.contains(script)
  });

  let known: HashSet<String> = catalog.iter().map(|item| item.script.clone()).collect();
  for name in &file_names {
    if !known.contains(name) {
      catalog.push(ScriptMenuItem {
        label: name.clone(),
        script: name.clone(),
      });
    }
  }

  catalog.sort_by(|a, b| a.script.to_lowercase().cmp(&b.script.to_lowercase()));
  save_script_catalog(&catalog)?;
  Ok(catalog)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn rejects_path_like_script_names() {
    for name in ["", "   ", "../evil.py", "dir/evil.py", "dir\\evil.py", "a..b.py"] {
      assert!(ensure_safe_script_name(name).is_err(), "should reject {name:?}");
    }
  }

  #[test]
  fn accepts_plain_file_names() {
    for name in ["hello.py", "my script.js", "a-b_c.cpp"] {
      assert!(ensure_safe_script_name(name).is_ok(), "should accept {name:?}");
    }
  }

  #[test]
  fn normalizes_ids_for_registry_keys() {
    assert_eq!(normalize_script_id("Hello World.py"), "hello-world");
    assert_eq!(normalize_script_id("a__b.py"), "a__b");
    assert_eq!(normalize_script_id("***.py"), "");
    assert_eq!(normalize_script_id("任务.py"), "");
  }

  #[test]
  fn script_templates_match_supported_extensions() {
    assert!(script_template("x.py").contains("print("));
    assert!(script_template("x.js").contains("console.log"));
    assert!(script_template("my-task.java").contains("public class my_task"));
    assert!(script_template("x.c").contains("#include <stdio.h>"));
    assert!(script_template("x.cpp").contains("#include <iostream>"));
    assert_eq!(script_template("x.txt"), "");
  }
}
