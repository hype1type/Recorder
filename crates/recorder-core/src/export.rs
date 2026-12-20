//! 单条记录导出文件夹（对应 Python `create_export_folders` / `_on_tree_export_row` 的目录逻辑）。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::errors::CoreError;
use crate::filename::safe_folder_name;
use crate::model::Record;
use crate::store::makedirs_retry;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportResult {
    pub folder: String,
    pub pic_folder: String,
    pub lab_folders: Vec<String>,
}

/// 在 `base_dir` 下为记录创建：
/// `<display_name>/`、`<display_name>/pic/`，以及每条送测一个
/// `<project>_<part_no>_<需求前30字或"无需求">_<送测日期>/`（上限 80 字符）。
pub fn export_record(base_dir: &Path, record: &Record) -> Result<ExportResult, CoreError> {
    let display = if record.display_name.trim().is_empty() {
        crate::ops::display_name_for(record)
    } else {
        record.display_name.clone()
    };
    let folder_name = safe_folder_name(&display, "record", 110);
    let folder = base_dir.join(&folder_name);
    makedirs_retry(&folder).map_err(|e| CoreError::Io(format!("创建文件夹失败：{}", e)))?;
    let pic = folder.join("pic");
    makedirs_retry(&pic).map_err(|e| CoreError::Io(format!("创建 pic 文件夹失败：{}", e)))?;

    let mut lab_folders = Vec::new();
    for lab in &record.lab_records {
        let req: String = lab
            .requirement
            .trim()
            .chars()
            .take(30)
            .collect::<String>()
            .trim()
            .to_string();
        let req_short = if req.is_empty() {
            "无需求".to_string()
        } else {
            req
        };
        let raw = format!(
            "{}_{}_{}_{}",
            record.project, record.part_no, req_short, lab.date
        );
        let name = safe_folder_name(&raw, "送测记录", 80);
        let dir: PathBuf = folder.join(&name);
        makedirs_retry(&dir).map_err(|e| CoreError::Io(format!("创建送测文件夹失败：{}", e)))?;
        lab_folders.push(dir.to_string_lossy().to_string());
    }
    Ok(ExportResult {
        folder: folder.to_string_lossy().to_string(),
        pic_folder: pic.to_string_lossy().to_string(),
        lab_folders,
    })
}

/// 导出失败时给用户的额外提示（对应 Python 对 OneDrive 同步占用的提醒）。
pub fn export_error_hint(err: &str) -> String {
    format!(
        "{}\n\n提示：若文件夹被 OneDrive 同步/杀毒软件瞬时占用，请稍后重试，或先暂停同步。",
        err
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::LabRecord;

    #[test]
    fn creates_folder_pic_and_lab_dirs() {
        let tmp = tempfile::tempdir().unwrap();
        let rec = Record {
            project: "P600".into(),
            part_no: "SN/01".into(),
            sample_type: "内部".into(),
            test_name: "静扭".into(),
            date: "2026-01-02".into(),
            display_name: "P600_内部_静扭_SN/01_2026-01-02".into(),
            lab_records: vec![LabRecord {
                lab_name: "材料实验室".into(),
                requirement: "做123456789012345678901234567890硬度测试".into(),
                date: "2026-01-03".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let out = export_record(tmp.path(), &rec).unwrap();
        let folder = PathBuf::from(&out.folder);
        assert!(folder.is_dir());
        assert!(PathBuf::from(&out.pic_folder).is_dir());
        assert_eq!(out.lab_folders.len(), 1);
        let lab_dir = PathBuf::from(&out.lab_folders[0]);
        assert!(lab_dir.is_dir());
        let lab_name = lab_dir.file_name().unwrap().to_string_lossy().to_string();
        assert!(lab_name.starts_with("P600_SN-01_"));
        assert!(lab_name.ends_with("_2026-01-03"));
        // 需求最多取前 30 个字符："做" + 29 个数字
        assert!(lab_name.contains("_做12345678901234567890123456789_"));
    }

    #[test]
    fn empty_requirement_uses_placeholder() {
        let tmp = tempfile::tempdir().unwrap();
        let rec = Record {
            project: "P600".into(),
            part_no: "A".into(),
            display_name: "rec".into(),
            lab_records: vec![LabRecord {
                lab_name: "线切割".into(),
                requirement: "".into(),
                date: "2026-01-03".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let out = export_record(tmp.path(), &rec).unwrap();
        let name = PathBuf::from(&out.lab_folders[0])
            .file_name()
            .unwrap()
            .to_string_lossy()
            .to_string();
        assert_eq!(name, "P600_A_无需求_2026-01-03");
    }
}