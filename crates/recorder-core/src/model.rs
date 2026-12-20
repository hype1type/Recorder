use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

// ==================== 业务常量（与 Python 原版逐项一致） ====================

/// 默认项目列表（不含"其他"）。
pub const DEFAULT_PROJECTS: &[&str] = &["NDE36", "P600", "一汽", "长安", "比亚迪", "小鹏", "岚图"];
pub const TEST_NAMES: &[&str] = &["3in1耐久", "整车耐久", "单减速箱耐久", "静扭", "HCF", "LCF", "其他"];
pub const SAMPLE_TYPES: &[&str] = &["客户返回件", "VAVE", "内部"];
pub const LAB_NAMES: &[&str] = &["材料实验室", "测量实验室", "线切割", "轴承实验室", "油品实验室"];
/// 勾选"已完成"后需要填写送测结果的实验室（线切割除外）。
pub const LAB_RESULT_LABS: &[&str] = &["材料实验室", "测量实验室", "轴承实验室", "油品实验室"];
/// 主界面送测快捷按钮：[短名, 实验室全名]
pub const LAB_SHORT_BUTTONS: &[(&str, &str)] = &[
    ("材料", "材料实验室"),
    ("测量", "测量实验室"),
    ("切割", "线切割"),
    ("轴承", "轴承实验室"),
    ("油品", "油品实验室"),
];
/// 送测中窗口的待完成分类筛选：[分类名, 对应实验室]
pub const PENDING_LAB_CATEGORIES: &[(&str, &str)] = &[
    ("材料", "材料实验室"),
    ("轴承", "轴承实验室"),
    ("线切割", "线切割"),
    ("化学", "油品实验室"),
    ("测量", "测量实验室"),
];
pub const WEEK: &[&str] = &["日", "一", "二", "三", "四", "五", "六"];

pub const STATUS_ACTIVE: &str = "未失效";
pub const STATUS_FAILED: &str = "失效";
pub const CATEGORY_DOING: &str = "进行中";
pub const CATEGORY_DONE: &str = "已完成";
pub const OTHER: &str = "其他";

pub const EMAIL_HISTORY_MAX: usize = 20;

pub const WORD_TEMPLATE_NAME: &str =
    "RF OC 15704-4_F 物理实验室测试申请单_Xpeng垫片.docx";
pub const OIL_TEMPLATE_NAME: &str =
    "RF OC 15704-5_E-化学实验室测试申请单-P600减速箱耐久SN00011.docx";
pub const MEASUREMENT_FORM_NAME: &str = "RF OC 15705-1_E - new.xlsm";
pub const REPORT_TYPES: &[&str] = &[
    "正式报告，内部使用 / Formal report for internal",
    "无需报告，仅提交数据 Formless, only data",
];
pub const SAMPLE_CONDITIONS: &[&str] = &["/", "渗碳淬火", "通淬", "感应淬火"];
pub const WORD_MAX_SAMPLES: usize = 5;

// ==================== 数据模型 ====================

/// 一条送测记录（字段名与 Python 原版 memory.json 完全一致）。
///
/// 已知字段之外的键通过 `extra` 原样保留，保证旧数据/未来版本字段不丢失。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct LabRecord {
    #[serde(default)]
    pub lab_name: String,
    #[serde(default)]
    pub requirement: String,
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub time: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub done: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub done_date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retrieved: Option<bool>,
    /// "normal" | "abnormal" | null
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub msg_path: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl LabRecord {
    pub fn is_done(&self) -> bool {
        matches!(self.done, Some(true))
    }
    pub fn is_retrieved(&self) -> bool {
        matches!(self.retrieved, Some(true))
    }
    pub fn result_str(&self) -> &str {
        self.result.as_deref().unwrap_or("")
    }
}

/// 一条工作记录。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Record {
    #[serde(default)]
    pub project: String,
    #[serde(default)]
    pub part_no: String,
    #[serde(default)]
    pub sample_type: String,
    #[serde(default)]
    pub test_name: String,
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub project_no: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub failure_note: Option<String>,
    #[serde(default)]
    pub photo: bool,
    #[serde(default)]
    pub send: bool,
    #[serde(default)]
    pub report: bool,
    #[serde(default)]
    pub report_date: Option<String>,
    #[serde(default)]
    pub lab_records: Vec<LabRecord>,
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub display_name: String,
    /// 仅当记录带此字段时才写出（旧记录无此键）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manually_completed: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Record {
    pub fn is_done(&self) -> bool {
        self.category == CATEGORY_DONE
    }
    pub fn is_failed(&self) -> bool {
        self.status == STATUS_FAILED
    }
}

/// memory.json 顶层结构。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Memory {
    #[serde(default)]
    pub project_numbers: Map<String, Value>,
    #[serde(default)]
    pub failure_notes: Map<String, Value>,
    #[serde(default)]
    pub records: Vec<Record>,
    #[serde(default)]
    pub failure_images: Map<String, Value>,
    /// 缺失时为 None，首次访问 `custom_projects` 时从历史数据推导并写回（与 Python 一致）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_projects: Option<Vec<String>>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Memory {
    pub fn failure_note(&self, key: &str) -> Option<String> {
        self.failure_notes
            .get(key)
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
    }
    pub fn failure_img_name(&self, key: &str) -> Option<String> {
        self.failure_images
            .get(key)
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
    }
    pub fn project_no(&self, project: &str) -> String {
        self.project_numbers
            .get(project)
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string()
    }
}

/// 主界面表单快照（`form_upsert` / 送测按钮的输入）。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct FormInput {
    #[serde(default)]
    pub project: String,
    #[serde(default)]
    pub part_no: String,
    #[serde(default)]
    pub sample_type: String,
    #[serde(default)]
    pub test_name: String,
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub project_no: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub photo: bool,
    #[serde(default)]
    pub send: bool,
    #[serde(default)]
    pub report: bool,
    #[serde(default)]
    pub report_date: Option<String>,
}

impl FormInput {
    pub fn trimmed(&self) -> FormInput {
        let mut f = self.clone();
        f.project = f.project.trim().to_string();
        f.part_no = f.part_no.trim().to_string();
        f.sample_type = f.sample_type.trim().to_string();
        f.test_name = f.test_name.trim().to_string();
        f.date = f.date.trim().to_string();
        f.project_no = f.project_no.trim().to_string();
        f.status = f.status.trim().to_string();
        f.report_date = f
            .report_date
            .as_deref()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        f
    }
    /// 必填项全部非空才允许添加/自动保存（对应 Python `_form_filled`）。
    pub fn is_filled(&self) -> bool {
        let f = self.trimmed();
        !f.project.is_empty()
            && !f.part_no.is_empty()
            && !f.sample_type.is_empty()
            && !f.test_name.is_empty()
            && !f.date.is_empty()
            && !f.project_no.is_empty()
            && !f.status.is_empty()
    }
    pub fn record_key_value(&self) -> String {
        let f = self.trimmed();
        record_key_parts(&f.project, &f.part_no, &f.sample_type, &f.test_name)
    }
    pub fn failure_img_key(&self) -> String {
        let f = self.trimmed();
        failure_img_key_parts(&f.project, &f.project_no, &f.part_no)
    }
}

pub fn record_key_parts(project: &str, part_no: &str, sample_type: &str, test_name: &str) -> String {
    format!("{}_{}_{}_{}", project, part_no, sample_type, test_name)
}

pub fn failure_img_key_parts(project: &str, project_no: &str, part_no: &str) -> String {
    format!("{}|{}|{}", project, project_no, part_no)
}

pub fn record_key(record: &Record) -> String {
    record_key_parts(
        &record.project,
        &record.part_no,
        &record.sample_type,
        &record.test_name,
    )
}

pub fn failure_img_key(record: &Record) -> String {
    failure_img_key_parts(&record.project, &record.project_no, &record.part_no)
}

// ==================== 邮件 ====================

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct MailData {
    #[serde(default)]
    pub lab_name: String,
    #[serde(default)]
    pub to: String,
    #[serde(default)]
    pub cc: String,
    #[serde(default)]
    pub subject: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub attachment: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct LabHistory {
    #[serde(default)]
    pub to: Vec<String>,
    #[serde(default)]
    pub cc: Vec<String>,
}

/// email_history.json 顶层结构。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct EmailHistory {
    #[serde(default)]
    pub to: Vec<String>,
    #[serde(default)]
    pub cc: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by_lab: Option<Map<String, Value>>,
    #[serde(default)]
    pub attachments: Map<String, Value>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

// ==================== Word 申请单输入 ====================

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WordSample {
    #[serde(default)]
    pub sample_name: String,
    #[serde(default)]
    pub quantity: String,
    #[serde(default)]
    pub material: String,
    #[serde(default)]
    pub condition: String,
    #[serde(default)]
    pub test_item: String,
    #[serde(default)]
    pub criterion: String,
    #[serde(default)]
    pub additional: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WordRequestData {
    #[serde(default)]
    pub is_oil: bool,
    #[serde(default)]
    pub project_no: String,
    #[serde(default)]
    pub report_type: String,
    #[serde(default)]
    pub background: String,
    #[serde(default)]
    pub samples: Vec<WordSample>,
    #[serde(default)]
    pub receive_date: String,
    #[serde(default)]
    pub expected_date: String,
}

// ==================== 手机号/日期工具 ====================

pub fn today_str() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

pub fn add_days_str(date: &str, days: i64) -> String {
    match chrono::NaiveDate::parse_from_str(date.trim(), "%Y-%m-%d") {
        Ok(d) => (d + chrono::Duration::days(days))
            .format("%Y-%m-%d")
            .to_string(),
        Err(_) => date.to_string(),
    }
}

/// 把 `YYYY-MM-DD` 解析为 NaiveDate；非法返回 None（对应 Python `_parse`）。
pub fn parse_date(s: &str) -> Option<chrono::NaiveDate> {
    chrono::NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_key_excludes_date() {
        let r = Record {
            project: "P600".into(),
            part_no: "SN001".into(),
            sample_type: "内部".into(),
            test_name: "静扭".into(),
            date: "2026-01-01".into(),
            ..Default::default()
        };
        assert_eq!(record_key(&r), "P600_SN001_内部_静扭");
    }

    #[test]
    fn form_filled_requires_all_fields() {
        let mut f = FormInput {
            project: "P600".into(),
            part_no: "A".into(),
            sample_type: "内部".into(),
            test_name: "静扭".into(),
            date: "2026-01-01".into(),
            project_no: "X".into(),
            status: STATUS_ACTIVE.into(),
            ..Default::default()
        };
        assert!(f.is_filled());
        f.project_no = "  ".into();
        assert!(!f.is_filled());
    }
}