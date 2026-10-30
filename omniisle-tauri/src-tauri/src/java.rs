use std::path::Path;

pub(crate) fn sanitize_class_name(raw: &str) -> String {
  let mut class_name = String::new();
  for (index, ch) in raw.chars().enumerate() {
    let valid = if index == 0 {
      ch == '_' || ch == '$' || ch.is_ascii_alphabetic()
    } else {
      ch == '_' || ch == '$' || ch.is_ascii_alphanumeric()
    };
    class_name.push(if valid { ch } else { '_' });
  }

  if class_name.is_empty() {
    "Main".to_string()
  } else if class_name.chars().next().is_some_and(|ch| ch.is_ascii_digit()) {
    format!("_{}", class_name)
  } else {
    class_name
  }
}

pub(crate) fn package_name(source: &str) -> Option<String> {
  for line in source.lines() {
    let trimmed = line.trim();
    if trimmed.starts_with("package ") && trimmed.ends_with(';') {
      let package_name = trimmed
        .trim_start_matches("package ")
        .trim_end_matches(';')
        .trim();
      if !package_name.is_empty() {
        return Some(package_name.to_string());
      }
    }
  }

  None
}

pub(crate) fn declared_class_name(source: &str) -> Option<String> {
  for line in source.lines() {
    let trimmed = line.trim();
    if trimmed.starts_with("//") || trimmed.starts_with('*') {
      continue;
    }

    for marker in ["public class ", "class ", "public final class ", "final class "] {
      if let Some(rest) = trimmed.split_once(marker).map(|(_, rest)| rest) {
        let candidate = rest
          .chars()
          .take_while(|ch| ch == &'_' || ch == &'$' || ch.is_ascii_alphanumeric())
          .collect::<String>();
        if !candidate.is_empty() {
          return Some(candidate);
        }
      }
    }
  }

  None
}

/// Returns `(source, simple_class_name, qualified_main_class)` for a Java script.
pub(crate) fn compile_source_details(script_path: &Path) -> Result<(String, String, String), String> {
  let source = std::fs::read_to_string(script_path)
    .map_err(|e| format!("读取 Java 源码失败: {e}"))?;
  let fallback_name = script_path
    .file_stem()
    .and_then(|s| s.to_str())
    .map(sanitize_class_name)
    .unwrap_or_else(|| "Main".to_string());
  let simple_class_name = declared_class_name(&source).unwrap_or(fallback_name);
  let qualified_name = if let Some(package_name) = package_name(&source) {
    format!("{}.{}", package_name, simple_class_name)
  } else {
    simple_class_name.clone()
  };

  Ok((source, simple_class_name, qualified_name))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn sanitizes_java_class_names() {
    assert_eq!(sanitize_class_name("hello-world"), "hello_world");
    assert_eq!(sanitize_class_name("123abc"), "_23abc");
    assert_eq!(sanitize_class_name("$Main"), "$Main");
    assert_eq!(sanitize_class_name(""), "Main");
    assert_eq!(sanitize_class_name("任务"), "__");
  }

  #[test]
  fn parses_package_and_class_declarations() {
    let source = "package com.example.demo;\n\n// class NotThis\npublic class RealName {\n}\n";
    assert_eq!(package_name(source).as_deref(), Some("com.example.demo"));
    assert_eq!(declared_class_name(source).as_deref(), Some("RealName"));
  }

  #[test]
  fn handles_default_package_and_missing_declaration() {
    let source = "class Foo { }\n";
    assert_eq!(package_name(source), None);
    assert_eq!(declared_class_name(source).as_deref(), Some("Foo"));
  }
}
