//! 极简日志：`<数据目录>/logs/app-YYYY-MM-DD.log`（保留 7 天）+ `crash.log`（panic hook）。
//! 日志失败一律吞掉，不能影响主流程。

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static LOG_DIR: OnceLock<PathBuf> = OnceLock::new();

pub fn init(data_dir: &Path) {
    let dir = data_dir.join("logs");
    let _ = fs::create_dir_all(&dir);
    let _ = LOG_DIR.set(dir.clone());
    prune_old_logs(&dir, 7);

    // panic hook：写 crash.log（含位置与 backtrace），再走默认 hook
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown".into());
        let payload = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "unknown panic".into());
        let bt = std::backtrace::Backtrace::force_capture();
        let line = format!("[{now}] PANIC at {location}: {payload}\n{bt}\n");
        if let Some(dir) = LOG_DIR.get() {
            if let Ok(mut f) = OpenOptions::new()
                .create(true)
                .append(true)
                .open(dir.join("crash.log"))
            {
                let _ = f.write_all(line.as_bytes());
            }
        }
        default_hook(info);
    }));
}

fn prune_old_logs(dir: &Path, keep_days: i64) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let cutoff = std::time::SystemTime::now()
        - std::time::Duration::from_secs((keep_days.max(1) as u64) * 86400);
    for e in entries.flatten() {
        let is_app_log = e
            .file_name()
            .to_string_lossy()
            .starts_with("app-");
        if !is_app_log {
            continue;
        }
        if let Ok(meta) = e.metadata() {
            if let Ok(modified) = meta.modified() {
                if modified < cutoff {
                    let _ = fs::remove_file(e.path());
                }
            }
        }
    }
}

pub fn write_line(level: &str, msg: &str) {
    let Some(dir) = LOG_DIR.get() else { return };
    let now = chrono::Local::now();
    let line = format!("[{}] [{}] {}\n", now.format("%Y-%m-%d %H:%M:%S"), level, msg);
    let file = dir.join(format!("app-{}.log", now.format("%Y-%m-%d")));
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(file) {
        let _ = f.write_all(line.as_bytes());
    }
}

/// 最近 n 行日志（按天倒序合并，供诊断使用；当前前端未直接展示，便于排障命令调用）。
#[allow(dead_code)]
pub fn tail(lines: usize) -> Vec<String> {
    let Some(dir) = LOG_DIR.get() else { return Vec::new() };
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .map(|n| n.to_string_lossy().starts_with("app-"))
                .unwrap_or(false)
        })
        .collect();
    files.sort();
    files.reverse();
    let mut out: Vec<String> = Vec::new();
    for f in files {
        if let Ok(text) = fs::read_to_string(&f) {
            let mut ls: Vec<String> = text.lines().map(|s| s.to_string()).collect();
            ls.reverse();
            out.extend(ls);
            if out.len() >= lines {
                break;
            }
        }
    }
    out.truncate(lines);
    out.reverse();
    out
}

#[macro_export]
macro_rules! log_info {
    ($($arg:tt)*) => { $crate::logging::write_line("INFO", &format!($($arg)*)) };
}

#[macro_export]
macro_rules! log_error {
    ($($arg:tt)*) => { $crate::logging::write_line("ERROR", &format!($($arg)*)) };
}