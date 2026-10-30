use std::io::Write;
use std::path::Path;
use std::sync::Mutex;

use crate::paths;

/// Date of the last retention sweep. `write_log` runs on every log line, so the
/// expensive directory scan is limited to the first write of each day.
static LAST_PURGE_DATE: Mutex<Option<String>> = Mutex::new(None);

// Returns (YYYY-MM-DD, HH:MM:SS) using the local wall-clock time.
pub(crate) fn local_time() -> (String, String) {
  #[cfg(target_os = "windows")]
  {
    use windows_sys::Win32::Foundation::SYSTEMTIME;
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    let mut st: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut st) };
    let date = format!("{:04}-{:02}-{:02}", st.wYear, st.wMonth, st.wDay);
    let time = format!("{:02}:{:02}:{:02}", st.wHour, st.wMinute, st.wSecond);
    return (date, time);
  }
  #[cfg(not(target_os = "windows"))]
  {
    // Fallback: UTC from SystemTime (non-Windows platforms).
    let secs = std::time::SystemTime::now()
      .duration_since(std::time::UNIX_EPOCH)
      .map(|d| d.as_secs())
      .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let seconds_of_day = secs % 86_400;
    let (year, month, day) = civil_from_days(days);
    let h = seconds_of_day / 3600;
    let mi = (seconds_of_day % 3600) / 60;
    let s = seconds_of_day % 60;
    (
      format!("{:04}-{:02}-{:02}", year, month, day),
      format!("{:02}:{:02}:{:02}", h, mi, s),
    )
  }
}

/// Converts days since 1970-01-01 to a civil (year, month, day) tuple.
/// Algorithm from Howard Hinnant's `civil_from_days`.
#[cfg_attr(target_os = "windows", allow(dead_code))]
fn civil_from_days(days: i64) -> (i32, u32, u32) {
  let z = days + 719_468;
  let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
  let doe = (z - era * 146_097) as u64;
  let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
  let y = yoe as i64 + era * 400;
  let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
  let mp = (5 * doy + 2) / 153;
  let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
  let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
  (if m <= 2 { y + 1 } else { y } as i32, m, d)
}

fn purge_old_logs_at(logs_dir: &Path) {
  let Ok(entries) = std::fs::read_dir(logs_dir) else {
    return;
  };
  let mut log_files: Vec<std::path::PathBuf> = entries
    .filter_map(|e| e.ok())
    .map(|e| e.path())
    .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("log"))
    .collect();
  log_files.sort();
  const KEEP_DAYS: usize = 30;
  if log_files.len() > KEEP_DAYS {
    for old in log_files.iter().take(log_files.len() - KEEP_DAYS) {
      let _ = std::fs::remove_file(old);
    }
  }
}

pub(crate) fn purge_old_logs() {
  let Some(logs_dir) = paths::resolve_logs_dir() else {
    return;
  };
  purge_old_logs_at(&logs_dir);
  if let Ok(mut guard) = LAST_PURGE_DATE.lock() {
    *guard = Some(local_time().0);
  }
}

fn purge_old_logs_if_new_day(logs_dir: &Path, date: &str) {
  let should_purge = match LAST_PURGE_DATE.lock() {
    Ok(mut guard) => {
      if guard.as_deref() == Some(date) {
        false
      } else {
        *guard = Some(date.to_string());
        true
      }
    }
    Err(_) => true,
  };

  if should_purge {
    purge_old_logs_at(logs_dir);
  }
}

pub(crate) fn write_log(level: &str, message: &str) {
  let (date, time) = local_time();
  let Some(logs_dir) = paths::resolve_logs_dir() else {
    return;
  };
  let path = logs_dir.join(format!("{}.log", date));
  let line = format!("[{}] [{}] {}\n", time, level, message);
  if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
    let _ = f.write_all(line.as_bytes());
  }
  purge_old_logs_if_new_day(&logs_dir, &date);
}

#[cfg(test)]
mod tests {
  use super::civil_from_days;

  #[test]
  fn converts_epoch_days_to_dates() {
    assert_eq!(civil_from_days(0), (1970, 1, 1));
    assert_eq!(civil_from_days(11_017), (2000, 3, 1));
    assert_eq!(civil_from_days(20_000), (2024, 10, 4));
  }
}
