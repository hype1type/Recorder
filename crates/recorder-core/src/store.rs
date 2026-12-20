//! memory.json / email_history.json 的持久化边界。
//!
//! 数据安全约定（对齐 CarRe AGENTS.md §4）：
//! - 写盘只走本模块；原子写（同目录唯一临时文件 + rename）。
//! - 所有"整文件读改写"走 `update_memory` / `update_email_history`：互斥锁串行化，
//!   闭包返回 Err 不写盘，内容没变不写盘。
//! - memory.json 解析失败时返回 `CoreError::Corrupt`，**绝不**用空数据覆盖（比 Python 原版更安全）。

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::Value;

use crate::errors::CoreError;
use crate::model::{EmailHistory, Memory, Record};
use crate::paths::StorePaths;

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

pub fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// 原子写：同目录唯一临时文件（pid + 自增序号）→ rename 覆盖。
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("data");
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = path.with_file_name(format!(".{}.{}.{}.tmp", name, std::process::id(), seq));
    fs::write(&tmp, bytes)?;
    match fs::rename(&tmp, path) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = fs::remove_file(&tmp);
            Err(e)
        }
    }
}

/// 创建目录；被同步/杀软瞬时占用时短暂重试（对应 Python `makedirs_retry`）。
pub fn makedirs_retry(path: &Path) -> std::io::Result<()> {
    for i in 0..3 {
        match fs::create_dir_all(path) {
            Ok(()) => return Ok(()),
            Err(e) => {
                let transient = e.kind() == std::io::ErrorKind::PermissionDenied
                    || matches!(e.raw_os_error(), Some(32) | Some(33));
                if transient && i < 2 {
                    std::thread::sleep(Duration::from_millis(300));
                    continue;
                }
                return Err(e);
            }
        }
    }
    Ok(())
}

pub struct MemoryStore {
    paths: StorePaths,
    mem_lock: Mutex<()>,
    email_lock: Mutex<()>,
}

impl MemoryStore {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            paths: StorePaths::new(dir),
            mem_lock: Mutex::new(()),
            email_lock: Mutex::new(()),
        }
    }

    pub fn paths(&self) -> &StorePaths {
        &self.paths
    }

    pub fn dir(&self) -> &Path {
        &self.paths.dir
    }

    // ---------------- memory.json ----------------

    /// 读 memory.json。不存在 → 空 Memory；损坏 → Err（防止覆盖用户数据）。
    pub fn load_memory(&self) -> Result<Memory, CoreError> {
        let path = self.paths.memory_file();
        let text = match fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Memory::default()),
            Err(e) => return Err(CoreError::Io(format!("{}：{}", path.display(), e))),
        };
        if text.trim().is_empty() {
            return Ok(Memory::default());
        }
        let value: Value = serde_json::from_str(&text).map_err(|e| {
            CoreError::Corrupt(format!("{} 不是合法 JSON（{}）", path.display(), e))
        })?;
        if !value.is_object() {
            return Err(CoreError::Corrupt(format!(
                "{} 顶层必须是 JSON 对象",
                path.display()
            )));
        }
        let mem: Memory = serde_json::from_value(value).map_err(|e| {
            CoreError::Corrupt(format!("{} 字段格式不符合预期（{}）", path.display(), e))
        })?;
        Ok(mem)
    }

    /// 写 memory.json（原子写，UTF-8 不转义，2 空格缩进——与原版格式一致）。
    pub fn save_memory(&self, mem: &Memory) -> Result<(), CoreError> {
        let text = serde_json::to_string_pretty(mem)?;
        write_atomic(&self.paths.memory_file(), text.as_bytes()).map_err(|e| {
            CoreError::Io(format!("写入 memory.json 失败：{}", e))
        })
    }

    /// 串行化的整文件读改写：闭包 Err 不写盘；序列化结果与读入相同则跳过写盘。
    pub fn update_memory<T, F>(&self, f: F) -> Result<T, CoreError>
    where
        F: FnOnce(&mut Memory) -> Result<T, CoreError>,
    {
        let _guard = self.mem_lock.lock().unwrap_or_else(|p| p.into_inner());
        let mut mem = self.load_memory()?;
        let before = serde_json::to_string_pretty(&mem)?;
        let out = f(&mut mem)?;
        let after = serde_json::to_string_pretty(&mem)?;
        if before != after {
            write_atomic(&self.paths.memory_file(), after.as_bytes())
                .map_err(|e| CoreError::Io(format!("写入 memory.json 失败：{}", e)))?;
        }
        Ok(out)
    }

    /// 只读访问（不加写盘）：用于展示类查询。
    pub fn read_memory<T, F>(&self, f: F) -> Result<T, CoreError>
    where
        F: FnOnce(&Memory) -> T,
    {
        let _guard = self.mem_lock.lock().unwrap_or_else(|p| p.into_inner());
        let mem = self.load_memory()?;
        Ok(f(&mem))
    }

    // ---------------- email_history.json ----------------

    pub fn load_email_history(&self) -> Result<EmailHistory, CoreError> {
        let path = self.paths.email_history_file();
        let text = match fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok(EmailHistory::default())
            }
            Err(e) => return Err(CoreError::Io(format!("{}：{}", path.display(), e))),
        };
        if text.trim().is_empty() {
            return Ok(EmailHistory::default());
        }
        let value: Value = serde_json::from_str(&text).map_err(|e| {
            CoreError::Corrupt(format!("{} 不是合法 JSON（{}）", path.display(), e))
        })?;
        if !value.is_object() {
            return Err(CoreError::Corrupt(format!(
                "{} 顶层必须是 JSON 对象",
                path.display()
            )));
        }
        Ok(serde_json::from_value(value)?)
    }

    pub fn save_email_history(&self, hist: &EmailHistory) -> Result<(), CoreError> {
        let text = serde_json::to_string_pretty(hist)?;
        write_atomic(&self.paths.email_history_file(), text.as_bytes())
            .map_err(|e| CoreError::Io(format!("写入 email_history.json 失败：{}", e)))
    }

    pub fn update_email_history<T, F>(&self, f: F) -> Result<T, CoreError>
    where
        F: FnOnce(&mut EmailHistory) -> Result<T, CoreError>,
    {
        let _guard = self.email_lock.lock().unwrap_or_else(|p| p.into_inner());
        let mut hist = self.load_email_history()?;
        let before = serde_json::to_string_pretty(&hist)?;
        let out = f(&mut hist)?;
        let after = serde_json::to_string_pretty(&hist)?;
        if before != after {
            write_atomic(&self.paths.email_history_file(), after.as_bytes())
                .map_err(|e| CoreError::Io(format!("写入 email_history.json 失败：{}", e)))?;
        }
        Ok(out)
    }

    // ---------------- 失效图片文件 ----------------

    /// 把失效图片写盘/删除并登记到 `memory.failure_images`（调用方负责随后保存 memory）。
    /// `jpeg`: Some(字节) = 写入新图；None = 删除已有图。对应 Python `_persist_fail_img`。
    pub fn persist_failure_image(
        &self,
        mem: &mut Memory,
        key: &str,
        jpeg: Option<&[u8]>,
    ) -> Result<(), CoreError> {
        let old = mem.failure_img_name(key);
        let new_name = match jpeg {
            None => {
                mem.failure_images.remove(key);
                None
            }
            Some(bytes) => {
                let dir = self.paths.fail_img_dir();
                makedirs_retry(&dir).map_err(|e| CoreError::Io(format!("创建失效图片目录失败：{}", e)))?;
                let name = format!("img_{}.jpg", now_millis());
                fs::write(dir.join(&name), bytes)
                    .map_err(|e| CoreError::Io(format!("写入失效图片失败：{}", e)))?;
                mem.failure_images
                    .insert(key.to_string(), Value::String(name.clone()));
                Some(name)
            }
        };
        if let Some(old) = old {
            if Some(&old) != new_name.as_ref() {
                let _ = fs::remove_file(self.paths.fail_img_dir().join(old));
            }
        }
        Ok(())
    }

    pub fn failure_image_path(&self, mem: &Memory, key: &str) -> Option<PathBuf> {
        mem.failure_img_name(key)
            .map(|n| self.paths.fail_img_dir().join(n))
    }

    /// 删除记录时同步清理它的失效图片文件与登记（对应 Python `_delete_failure_image`）。
    pub fn remove_failure_image(&self, mem: &mut Memory, record: &Record) {
        let key = crate::model::failure_img_key(record);
        if let Some(old) = mem.failure_img_name(&key) {
            mem.failure_images.remove(&key);
            let _ = fs::remove_file(self.paths.fail_img_dir().join(old));
        }
    }
}