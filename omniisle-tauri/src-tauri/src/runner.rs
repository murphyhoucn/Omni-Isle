use serde::Serialize;
use std::io::{BufRead, BufReader};
#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;
use std::sync::Mutex;
use std::thread;
use tauri::Emitter;

use crate::catalog::ensure_safe_script_name;
use crate::config::load_or_init_env_config;
use crate::java::compile_source_details;
use crate::logging::write_log;
use crate::paths;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

/// Upper bound for the copy of stdout/stderr kept in `ScriptRunResult`.
/// Output is still streamed line-by-line to the frontend; this only guards
/// against unbounded memory growth for very chatty scripts.
const MAX_CAPTURED_OUTPUT_BYTES: usize = 1024 * 1024;

#[derive(Serialize)]
pub(crate) struct ScriptRunResult {
  pub(crate) success: bool,
  pub(crate) exit_code: i32,
  pub(crate) stdout: String,
  pub(crate) stderr: String,
}

#[derive(Serialize, Clone)]
pub(crate) struct ScriptLogEvent {
  stream: String,
  line: String,
}

/// PIDs of child processes started for script runs. They are terminated when
/// the app exits so quitting OmniIsle does not leave Python/Node/GCC children
/// running in the background.
static ACTIVE_CHILDREN: Mutex<Vec<u32>> = Mutex::new(Vec::new());

fn register_child(pid: u32) {
  if let Ok(mut guard) = ACTIVE_CHILDREN.lock() {
    guard.push(pid);
  }
}

fn unregister_child(pid: u32) {
  if let Ok(mut guard) = ACTIVE_CHILDREN.lock() {
    guard.retain(|active| *active != pid);
  }
}

pub(crate) fn terminate_active_children() {
  #[cfg(target_os = "windows")]
  {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};

    let pids: Vec<u32> = ACTIVE_CHILDREN
      .lock()
      .map(|guard| guard.clone())
      .unwrap_or_default();

    for pid in &pids {
      unsafe {
        let handle = OpenProcess(PROCESS_TERMINATE, 0, *pid);
        if !handle.is_null() {
          let _ = TerminateProcess(handle, 1);
          let _ = CloseHandle(handle);
        }
      }
    }

    if !pids.is_empty() {
      write_log("INFO", &format!("terminated {} running child process(es) on exit", pids.len()));
    }
  }

  #[cfg(not(target_os = "windows"))]
  {
    // No portable way to terminate child processes without extra dependencies.
  }
}

fn configured_env_value(env_name: &str) -> Option<String> {
  if let Ok(environments) = load_or_init_env_config() {
    if let Some(found) = environments
      .iter()
      .find(|item| item.name.trim().eq_ignore_ascii_case(env_name))
    {
      let configured = found.executable_path.trim();
      if !configured.is_empty() {
        return Some(configured.to_string());
      }
    }
  }

  None
}

fn configured_env_value_any(env_names: &[&str]) -> Option<String> {
  for env_name in env_names {
    if let Some(configured) = configured_env_value(env_name) {
      return Some(configured);
    }
  }

  None
}

fn normalize_executable_name(executable_name: &str) -> String {
  if cfg!(target_os = "windows") {
    let lowered = executable_name.to_ascii_lowercase();
    if lowered.ends_with(".exe") {
      return executable_name.to_string();
    }
    return format!("{}.exe", executable_name);
  }

  executable_name.to_string()
}

fn resolve_env_command(configured: &str, executable_name: &str) -> String {
  let trimmed = configured.trim();
  if trimmed.is_empty() {
    return executable_name.to_string();
  }

  let configured_path = Path::new(trimmed);
  if configured_path.is_dir() {
    let candidate_name = normalize_executable_name(executable_name);
    let candidate = configured_path.join(&candidate_name);
    if candidate.exists() {
      return candidate.to_string_lossy().to_string();
    }
    return configured_path.join(executable_name).to_string_lossy().to_string();
  }

  trimmed.to_string()
}

fn resolve_related_env_command(configured: &str, executable_name: &str) -> String {
  let trimmed = configured.trim();
  if trimmed.is_empty() {
    return executable_name.to_string();
  }

  let configured_path = Path::new(trimmed);
  if configured_path.is_dir() {
    return resolve_env_command(trimmed, executable_name);
  }

  if let Some(parent) = configured_path.parent() {
    let candidate = parent.join(normalize_executable_name(executable_name));
    if candidate.exists() {
      return candidate.to_string_lossy().to_string();
    }
  }

  executable_name.to_string()
}

fn configured_env_bin_dir_any(env_names: &[&str]) -> Option<PathBuf> {
  let configured = configured_env_value_any(env_names)?;
  let configured_path = Path::new(configured.trim());
  if configured_path.is_dir() {
    return Some(configured_path.to_path_buf());
  }
  configured_path.parent().map(|path| path.to_path_buf())
}

fn infer_toolchain_root(bin_dir: &Path) -> Option<PathBuf> {
  if bin_dir
    .file_name()
    .and_then(|name| name.to_str())
    .is_some_and(|name| name.eq_ignore_ascii_case("bin"))
  {
    return bin_dir.parent().map(|path| path.to_path_buf());
  }

  let nested_bin = bin_dir.join("bin");
  if nested_bin.exists() && nested_bin.is_dir() {
    return Some(bin_dir.to_path_buf());
  }

  None
}

fn prepend_command_path(command: &mut Command, dir: &Path) {
  let key = if cfg!(target_os = "windows") { "Path" } else { "PATH" };
  let sep = if cfg!(target_os = "windows") { ";" } else { ":" };
  let existing = std::env::var_os(key).unwrap_or_default();
  let mut merged = dir.as_os_str().to_os_string();
  if !existing.is_empty() {
    merged.push(sep);
    merged.push(existing);
  }
  command.env(key, merged);
}

fn apply_mingw_toolchain_env(command: &mut Command) {
  if let Some(bin_dir) = configured_env_bin_dir_any(&["GCC/G++", "GCC"]) {
    prepend_command_path(command, &bin_dir);
    command.arg("-B").arg(&bin_dir);
    if let Some(root_dir) = infer_toolchain_root(&bin_dir) {
      command.arg(format!("--sysroot={}", root_dir.to_string_lossy()));
    }
  }
}

fn apply_mingw_runtime_env(command: &mut Command) {
  if let Some(bin_dir) = configured_env_bin_dir_any(&["GCC/G++", "GCC"]) {
    prepend_command_path(command, &bin_dir);
  }
}

fn choose_env_executable(env_name: &str, fallback: &str) -> String {
  if let Some(configured) = configured_env_value(env_name) {
    return resolve_env_command(&configured, fallback);
  }

  fallback.to_string()
}

fn choose_env_executable_any(env_names: &[&str], fallback: &str) -> String {
  if let Some(configured) = configured_env_value_any(env_names) {
    return resolve_env_command(&configured, fallback);
  }

  fallback.to_string()
}

fn choose_cpp_executable() -> String {
  if let Some(configured) = configured_env_value_any(&["GCC/G++", "GCC"]) {
    return resolve_env_command(&configured, "g++");
  }

  "g++".to_string()
}

fn choose_c_executable() -> String {
  choose_env_executable_any(&["GCC/G++", "GCC"], "gcc")
}

fn choose_java_runtime_executable() -> String {
  choose_env_executable("JAVA", "java")
}

fn choose_java_compiler_executable() -> String {
  if let Some(configured) = configured_env_value("JAVA") {
    return resolve_related_env_command(&configured, "javac");
  }

  "javac".to_string()
}

fn choose_python_executable() -> String {
  let default = if cfg!(target_os = "windows") {
    "python"
  } else {
    "python3"
  };
  choose_env_executable("PYTHON", default)
}

fn append_capped(buffer: &mut String, line: &str, truncated: &mut bool) {
  if buffer.len() < MAX_CAPTURED_OUTPUT_BYTES {
    buffer.push_str(line);
    buffer.push('\n');
  } else if !*truncated {
    buffer.push_str("[output truncated]\n");
    *truncated = true;
  }
}

fn run_command_with_stream(
  window: &tauri::Window,
  mut command: Command,
  launch_error_prefix: &str,
) -> Result<ScriptRunResult, String> {
  #[cfg(target_os = "windows")]
  command.creation_flags(CREATE_NO_WINDOW);

  let mut child = command
    .stdout(std::process::Stdio::piped())
    .stderr(std::process::Stdio::piped())
    .spawn()
    .map_err(|e| format!("{launch_error_prefix}: {e}"))?;

  let pid = child.id();
  register_child(pid);

  let stdout = match child.stdout.take() {
    Some(stdout) => stdout,
    None => {
      let _ = child.kill();
      let _ = child.wait();
      unregister_child(pid);
      return Err("无法获取 stdout 管道".to_string());
    }
  };
  let stderr = match child.stderr.take() {
    Some(stderr) => stderr,
    None => {
      let _ = child.kill();
      let _ = child.wait();
      unregister_child(pid);
      return Err("无法获取 stderr 管道".to_string());
    }
  };

  let (tx, rx) = mpsc::channel::<(String, String)>();

  let tx_out = tx.clone();
  let out_handle = thread::spawn(move || {
    let reader = BufReader::new(stdout);
    for line in reader.lines().map_while(Result::ok) {
      let _ = tx_out.send(("stdout".to_string(), line));
    }
  });

  let tx_err = tx.clone();
  let err_handle = thread::spawn(move || {
    let reader = BufReader::new(stderr);
    for line in reader.lines().map_while(Result::ok) {
      let _ = tx_err.send(("stderr".to_string(), line));
    }
  });

  drop(tx);

  let mut stdout_all = String::new();
  let mut stderr_all = String::new();
  let mut stdout_truncated = false;
  let mut stderr_truncated = false;

  for (stream, line) in rx {
    let payload = ScriptLogEvent {
      stream: stream.clone(),
      line: line.clone(),
    };
    let _ = window.emit("script-log", payload);

    if stream == "stdout" {
      append_capped(&mut stdout_all, &line, &mut stdout_truncated);
    } else {
      append_capped(&mut stderr_all, &line, &mut stderr_truncated);
    }
  }

  let _ = out_handle.join();
  let _ = err_handle.join();

  let status = child
    .wait()
    .map_err(|e| format!("等待进程结束失败: {e}"));
  unregister_child(pid);
  let status = status?;

  Ok(ScriptRunResult {
    success: status.success(),
    exit_code: status.code().unwrap_or(-1),
    stdout: stdout_all,
    stderr: stderr_all,
  })
}

pub(crate) fn open_path_in_default_editor(path: &Path) -> Result<(), String> {
  crate::shell::open_target(&path.to_string_lossy())
    .map_err(|e| format!("打开默认编辑器失败: {e}"))
}

pub(crate) fn run_script_blocking(
  window: &tauri::Window,
  script_name: String,
  target_path: Option<String>,
) -> Result<ScriptRunResult, String> {
  ensure_safe_script_name(&script_name)?;

  let script_name = script_name.trim().to_string();
  let ext = Path::new(&script_name)
    .extension()
    .and_then(|s| s.to_str())
    .unwrap_or("")
    .to_ascii_lowercase();

  let script_path = paths::resolve_script_path(&script_name)?;

  write_log("RUN", &format!("script started: {script_name} (ext={ext})"));
  let run_one = |mut command: Command, launch_error_prefix: &str| -> Result<ScriptRunResult, String> {
    if let Some(target) = target_path.clone() {
      if !target.trim().is_empty() {
        command.arg(target);
      }
    }
    run_command_with_stream(window, command, launch_error_prefix)
  };

  match ext.as_str() {
    "py" => {
      let python_exe = choose_python_executable();
      let mut command = Command::new(&python_exe);
      command
        .env("PYTHONIOENCODING", "utf-8")
        .env("PYTHONUTF8", "1")
        .arg(Path::new(&script_path));
      run_one(command, "启动 Python 失败")
    }
    "js" | "mjs" | "cjs" => {
      let node_exe = choose_env_executable("NODE", "node");
      let mut command = Command::new(&node_exe);
      command.arg(Path::new(&script_path));
      run_one(command, "启动 Node 失败")
    }
    "java" => {
      let javac_exe = choose_java_compiler_executable();
      let java_exe = choose_java_runtime_executable();
      let (source, simple_class_name, main_class) = compile_source_details(&script_path)?;
      let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
      let compile_dir = paths::resolve_tmp_dir()?.join(format!("omniisle_java_{}", now));
      std::fs::create_dir_all(&compile_dir)
        .map_err(|e| format!("创建 Java 编译目录失败: {e}"))?;
      let source_path = compile_dir.join(format!("{}.java", simple_class_name));
      std::fs::write(&source_path, source)
        .map_err(|e| format!("写入临时 Java 源码失败: {e}"))?;

      let mut compile = Command::new(&javac_exe);
      compile
        .arg("-encoding")
        .arg("UTF-8")
        .arg("-d")
        .arg(&compile_dir)
        .arg(&source_path);

      let compile_result = run_command_with_stream(window, compile, "调用 javac 编译失败")?;
      if !compile_result.success {
        let _ = std::fs::remove_dir_all(&compile_dir);
        return Ok(compile_result);
      }

      let mut run = Command::new(&java_exe);
      run.arg("-cp").arg(&compile_dir).arg(&main_class);
      if let Some(target) = target_path.clone() {
        if !target.trim().is_empty() {
          run.arg(target);
        }
      }
      let run_result = run_command_with_stream(window, run, "启动 Java 失败");
      let _ = std::fs::remove_dir_all(&compile_dir);
      run_result
    }
    "c" | "cpp" | "cc" | "cxx" => {
      let is_cpp = ext == "cpp" || ext == "cc" || ext == "cxx";
      let compiler = if is_cpp {
        choose_cpp_executable()
      } else {
        choose_c_executable()
      };

      let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
      let stem = Path::new(&script_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("script");
      let binary_name = if cfg!(target_os = "windows") {
        format!("omniisle_{}_{}.exe", stem, now)
      } else {
        format!("omniisle_{}_{}", stem, now)
      };
      let binary_path = paths::resolve_tmp_dir()?.join(binary_name);

      let mut compile = Command::new(&compiler);
      apply_mingw_toolchain_env(&mut compile);
      compile
        .arg(Path::new(&script_path))
        .arg("-o")
        .arg(&binary_path);

      let compile_result = run_command_with_stream(window, compile, "调用 GCC 编译失败")?;
      if !compile_result.success {
        return Ok(compile_result);
      }

      let mut run = Command::new(&binary_path);
      apply_mingw_runtime_env(&mut run);
      let run_result = run_one(run, "运行编译结果失败");
      let _ = std::fs::remove_file(&binary_path);
      run_result
    }
    _ => Err(format!("不支持的脚本类型: {}", script_name)),
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn normalizes_windows_executable_names() {
    if cfg!(target_os = "windows") {
      assert_eq!(normalize_executable_name("python"), "python.exe");
      assert_eq!(normalize_executable_name("python.exe"), "python.exe");
      assert_eq!(normalize_executable_name("Python.EXE"), "Python.EXE");
    } else {
      assert_eq!(normalize_executable_name("python"), "python");
    }
  }

  #[test]
  fn resolves_configured_directory_to_executable() {
    let base = std::env::temp_dir().join(format!(
      "omniisle_env_test_{}_{}",
      std::process::id(),
      std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
    ));
    std::fs::create_dir_all(&base).expect("create dir");

    let user_path = if cfg!(target_os = "windows") { "tool.exe" } else { "tool" };
    std::fs::write(base.join(user_path), "").expect("write file");

    let resolved = resolve_env_command(&base.to_string_lossy(), "tool");
    assert_eq!(Path::new(&resolved).file_name().and_then(|s| s.to_str()), Some(user_path));

    let _ = std::fs::remove_dir_all(&base);
  }

  #[test]
  fn infers_toolchain_root_from_bin_directory() {
    let base = std::env::temp_dir().join(format!(
      "omniisle_toolchain_test_{}_{}",
      std::process::id(),
      std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
    ));
    let bin = base.join("mingw64").join("bin");
    std::fs::create_dir_all(&bin).expect("create bin");

    assert_eq!(infer_toolchain_root(&bin), Some(bin.parent().expect("parent").to_path_buf()));

    let _ = std::fs::remove_dir_all(&base);
  }
}
