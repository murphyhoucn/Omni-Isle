use serde::Serialize;
use std::collections::VecDeque;
use std::sync::Mutex;
use tauri::Manager;

use crate::logging::write_log;

#[derive(Serialize, Clone)]
pub(crate) struct StartupJob {
  pub(crate) script: String,
  pub(crate) target_path: Option<String>,
}

/// Jobs forwarded by secondary instances. A queue (instead of a single slot)
/// keeps every right-click invocation when several arrive before the frontend
/// has consumed them.
pub(crate) struct AppState {
  startup_jobs: Mutex<VecDeque<StartupJob>>,
}

impl AppState {
  pub(crate) fn new(jobs: Vec<StartupJob>) -> Self {
    Self {
      startup_jobs: Mutex::new(jobs.into()),
    }
  }

  pub(crate) fn pop_startup_job(&self) -> Option<StartupJob> {
    self.startup_jobs.lock().ok()?.pop_front()
  }

  pub(crate) fn push_startup_job(&self, job: StartupJob) {
    if let Ok(mut guard) = self.startup_jobs.lock() {
      guard.push_back(job);
    }
  }
}

/// `--silent` is written into the `Run` registry value so an autostart launch
/// stays in the tray instead of popping the island on login.
pub(crate) fn is_silent_start(args: &[String]) -> bool {
  args
    .iter()
    .any(|arg| arg.trim().eq_ignore_ascii_case("--silent"))
}

pub(crate) fn forward_startup_job(app: &tauri::AppHandle, startup_job: Option<StartupJob>) {
  if let Some(job) = startup_job {
    if let Some(state) = app.try_state::<AppState>() {
      state.push_startup_job(job.clone());
    }
    write_log("INFO", &format!("startup job forwarded to primary instance: {}", job.script));
  }
}

pub(crate) fn parse_startup_job_from_list(args: &[String]) -> Option<StartupJob> {
  if args.is_empty() {
    return None;
  }

  let mut script: Option<String> = None;
  let mut target_path: Option<String> = None;
  // The list may or may not include argv[0] depending on caller (std::env::args vs plugin callback).
  // Scan from index 0 to support both shapes.
  let mut i = 0usize;

  while i < args.len() {
    let current = args[i].as_str();
    if let Some(value) = current.strip_prefix("--run-script=") {
      let cleaned = value.trim().trim_matches('"');
      if !cleaned.is_empty() {
        script = Some(cleaned.to_string());
      }
      i += 1;
      continue;
    }
    if let Some(value) = current.strip_prefix("--target=") {
      let cleaned = value.trim().trim_matches('"');
      if !cleaned.is_empty() {
        target_path = Some(cleaned.to_string());
      }
      i += 1;
      continue;
    }

    match current {
      "--run-script" if i + 1 < args.len() => {
        script = Some(args[i + 1].clone());
        i += 2;
      }
      "--target" if i + 1 < args.len() => {
        target_path = Some(args[i + 1].clone());
        i += 2;
      }
      _ => {
        i += 1;
      }
    }
  }

  if script.is_none() {
    let raw = args.join(" ");
    script = extract_flag_value(&raw, "--run-script");
    if target_path.is_none() {
      target_path = extract_flag_value(&raw, "--target");
    }
  }

  if script.is_none() {
    write_log(
      "INFO",
      &format!(
        "startup job parse skipped (no --run-script found). args={}",
        args.join(" | ")
      ),
    );
  }

  let job = script.map(|s| StartupJob {
    script: s,
    target_path,
  });

  if let Some(found) = job.as_ref() {
    write_log(
      "INFO",
      &format!(
        "startup job parsed from args: {}{}",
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

pub(crate) fn extract_flag_value(input: &str, flag: &str) -> Option<String> {
  let mut start = input.find(flag)? + flag.len();
  let bytes = input.as_bytes();

  while start < bytes.len() && bytes[start].is_ascii_whitespace() {
    start += 1;
  }

  if start < bytes.len() && bytes[start] == b'=' {
    start += 1;
  }

  while start < bytes.len() && bytes[start].is_ascii_whitespace() {
    start += 1;
  }

  if start >= bytes.len() {
    return None;
  }

  if bytes[start] == b'"' {
    let value_start = start + 1;
    let mut end = value_start;
    while end < bytes.len() && bytes[end] != b'"' {
      end += 1;
    }
    let value = input[value_start..end].trim();
    if value.is_empty() {
      None
    } else {
      Some(value.to_string())
    }
  } else {
    let mut end = start;
    while end < bytes.len() && !bytes[end].is_ascii_whitespace() {
      end += 1;
    }
    let value = input[start..end].trim();
    if value.is_empty() {
      None
    } else {
      Some(value.to_string())
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn args(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| item.to_string()).collect()
  }

  #[test]
  fn parses_equals_form() {
    let job = parse_startup_job_from_list(&args(&[
      "omniisle.exe",
      "--run-script=hello.py",
      "--target=C:\\tmp\\a b.txt",
    ]))
    .expect("job");
    assert_eq!(job.script, "hello.py");
    assert_eq!(job.target_path.as_deref(), Some("C:\\tmp\\a b.txt"));
  }

  #[test]
  fn parses_space_form_without_argv0() {
    let job = parse_startup_job_from_list(&args(&[
      "--run-script",
      "hello.py",
      "--target",
      "D:/data",
    ]))
    .expect("job");
    assert_eq!(job.script, "hello.py");
    assert_eq!(job.target_path.as_deref(), Some("D:/data"));
  }

  #[test]
  fn parses_quoted_joined_fallback() {
    let job = parse_startup_job_from_list(&args(&[
      "omniisle.exe",
      "--run-script \"hello world.py\" --target \"C:\\a b\"",
    ]))
    .expect("job");
    assert_eq!(job.script, "hello world.py");
    assert_eq!(job.target_path.as_deref(), Some("C:\\a b"));
  }

  #[test]
  fn returns_none_without_script() {
    assert!(parse_startup_job_from_list(&args(&["omniisle.exe", "--target", "x"])).is_none());
  }

  #[test]
  fn detects_silent_flag() {
    assert!(is_silent_start(&args(&["omniisle.exe", "--silent"])));
    assert!(!is_silent_start(&args(&["omniisle.exe", "--run-script", "a.py"])));
  }

  #[test]
  fn keeps_forwarded_jobs_in_fifo_order() {
    let state = AppState::new(vec![StartupJob {
      script: "first.py".to_string(),
      target_path: None,
    }]);
    state.push_startup_job(StartupJob {
      script: "second.py".to_string(),
      target_path: Some("D:/data".to_string()),
    });

    assert_eq!(state.pop_startup_job().expect("first job").script, "first.py");
    let second = state.pop_startup_job().expect("second job");
    assert_eq!(second.script, "second.py");
    assert_eq!(second.target_path.as_deref(), Some("D:/data"));
    assert!(state.pop_startup_job().is_none());
  }
}
