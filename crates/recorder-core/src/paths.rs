//! 数据目录解析（对应 Python 的 `APP_DIR` 逻辑 + 开发期便利）。
//!
//! 优先级：
//! 1. 环境变量 `RECORDER_HOME`（测试/开发/便携部署显式指定）
//! 2. `<exe_dir>/dist/memory.json` 存在 → 使用 `<exe_dir>/dist`（打包后 dist 目录）
//! 3. 从 exe 所在目录逐级向上（最多 6 层）找含 `memory.json` 的目录
//! 4. 继续向上找含 `data/memory.json` 的目录（`cargo run` 开发期）
//! 5. 兜底：`<exe_dir>`
//!
//! 生产（便携版）：把 `recorder-tauri.exe`、`memory.json`、模板文件、`邮件msg/`
//! 放在同一目录即可，与原版 Python 的目录约定一致。

use std::path::{Path, PathBuf};

pub fn resolve_data_dir(exe_dir: &Path, env_home: Option<&str>) -> PathBuf {
    if let Some(h) = env_home {
        let h = h.trim();
        if !h.is_empty() {
            return PathBuf::from(h);
        }
    }
    let dist_dir = exe_dir.join("dist");
    if dist_dir.join("memory.json").is_file() {
        return dist_dir;
    }
    let mut cur = Some(exe_dir);
    for _ in 0..=6 {
        let Some(dir) = cur else { break };
        if dir.join("memory.json").is_file() {
            return dir.to_path_buf();
        }
        cur = dir.parent();
    }
    let mut cur = Some(exe_dir);
    for _ in 0..=6 {
        let Some(dir) = cur else { break };
        if dir.join("data").join("memory.json").is_file() {
            return dir.join("data");
        }
        cur = dir.parent();
    }
    exe_dir.to_path_buf()
}

/// 数据目录内各类文件的统一入口。
#[derive(Debug, Clone)]
pub struct StorePaths {
    pub dir: PathBuf,
}

impl StorePaths {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }
    pub fn memory_file(&self) -> PathBuf {
        self.dir.join("memory.json")
    }
    pub fn email_history_file(&self) -> PathBuf {
        self.dir.join("email_history.json")
    }
    pub fn fail_img_dir(&self) -> PathBuf {
        self.dir.join("fail_images")
    }
    pub fn logs_dir(&self) -> PathBuf {
        self.dir.join("logs")
    }
    /// 邮件 .msg 目录（对应 Python `get_msg_dir`，去掉了原版硬编码的个人 OneDrive 路径）。
    pub fn msg_dir(&self) -> PathBuf {
        let candidates = [
            self.dir.join("邮件msg"),
            self.dir.join("dist").join("邮件msg"),
            self.dir
                .parent()
                .map(|p| p.join("dist").join("邮件msg"))
                .unwrap_or_default(),
        ];
        for c in candidates.iter() {
            if !c.as_os_str().is_empty() && c.is_dir() {
                return c.clone();
            }
        }
        let target = self.dir.join("邮件msg");
        let _ = std::fs::create_dir_all(&target);
        target
    }

    /// 模板目录（对应 Python `template_dir`）
    pub fn template_dir(&self) -> PathBuf {
        let candidates = [
            self.dir.join("模板"),
            self.dir
                .parent()
                .map(|p| p.join("模板"))
                .unwrap_or_default(),
        ];
        for c in candidates.iter() {
            if !c.as_os_str().is_empty() && c.is_dir() {
                return c.clone();
            }
        }
        self.dir.join("模板")
    }

    /// 物理实验室（材料）Word 模板（对应 Python `word_template_path`）
    pub fn word_template_path(&self) -> PathBuf {
        let local = self.dir.join(crate::model::WORD_TEMPLATE_NAME);
        if local.exists() {
            return local;
        }
        let archived = self.dir.join("旧版").join(crate::model::WORD_TEMPLATE_NAME);
        if archived.exists() {
            return archived;
        }
        local
    }

    /// 化学（油品）实验室 Word 模板（对应 Python `oil_template_path`）
    pub fn oil_template_path(&self) -> PathBuf {
        let candidates = [
            self.dir.join(crate::model::OIL_TEMPLATE_NAME),
            self.dir.join("dist").join(crate::model::OIL_TEMPLATE_NAME),
            self.dir
                .parent()
                .map(|p| p.join("dist").join(crate::model::OIL_TEMPLATE_NAME))
                .unwrap_or_default(),
        ];
        for c in candidates.iter() {
            if !c.as_os_str().is_empty() && c.exists() {
                return c.clone();
            }
        }
        candidates[0].clone()
    }

    /// 测量申请表（对应 Python `measurement_form_path`）
    pub fn measurement_form_path(&self) -> PathBuf {
        let local = self.dir.join(crate::model::MEASUREMENT_FORM_NAME);
        if local.exists() {
            return local;
        }
        local
    }

    /// QTest picker（对应 Python `qtest_executable_path`）
    pub fn qtest_executable_path(&self) -> PathBuf {
        let candidates = [
            self.dir.join("QTest_picker").join("QTest_picker.exe"),
            self.dir.join("dist").join("QTest_picker").join("QTest_picker.exe"),
            self.dir
                .parent()
                .map(|p| p.join("dist").join("QTest_picker").join("QTest_picker.exe"))
                .unwrap_or_default(),
            self.template_dir()
                .join("dist_v25")
                .join("QTest")
                .join("QTest_picker.exe"),
        ];
        for c in candidates.iter() {
            if !c.as_os_str().is_empty() && c.exists() {
                return c.clone();
            }
        }
        candidates[0].clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn env_home_wins() {
        let d = resolve_data_dir(Path::new("C:/app"), Some(" D:/data "));
        assert_eq!(d, PathBuf::from("D:/data"));
    }

    #[test]
    fn prefers_dist_memory() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir_all(root.join("dist")).unwrap();
        std::fs::write(root.join("dist").join("memory.json"), "{}").unwrap();
        assert_eq!(resolve_data_dir(root, None), root.join("dist"));
    }

    #[test]
    fn falls_back_to_exe_dir() {
        let tmp = tempfile::tempdir().unwrap();
        let exe = tmp.path().join("nested").join("bin");
        std::fs::create_dir_all(&exe).unwrap();
        assert_eq!(resolve_data_dir(&exe, None), exe);
        assert_eq!(resolve_data_dir(&exe, Some("  ")), exe);
    }
}