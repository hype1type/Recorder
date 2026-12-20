//! 邮件相关纯逻辑：内容模板、收件人默认值、按实验室的邮件历史与申请单附件记忆。

use serde_json::{Map, Value};

use crate::model::*;

// ==================== 默认收件人 / 内容模板 ====================

pub fn default_to_cc(lab_name: &str) -> (&'static str, &'static str) {
    match lab_name {
        "材料实验室" => (
            "zhanjih@schaeffler.com",
            "wangycu@schaeffler.com;zhengcong.guo@mail.schaeffler.com",
        ),
        "油品实验室" => ("", "wangycu@schaeffler.com;zhengcong.guo@mail.schaeffler.com"),
        "线切割" => (
            "wya@schaeffler.com",
            "wangycu@schaeffler.com;zhengcong.guo@mail.schaeffler.com",
        ),
        "轴承实验室" => (
            "huangdua@schaeffler.com",
            "wangycu@schaeffler.com;zhengcong.guo@mail.schaeffler.com",
        ),
        "测量实验室" => (
            "wang.yan@company.com",
            "wang.yingchun.guo@company.com; zhengcong@company.com",
        ),
        _ => ("", ""),
    }
}

/// 邮件正文模板（对应 Python `LabDialog.build_content`）。
pub fn build_content(
    lab_name: &str,
    project: &str,
    project_no: &str,
    part_no: &str,
    requirement: &str,
) -> String {
    match lab_name {
        "材料实验室" => format!(
            "Dear Mr Zhang,\n\n附件是订单，项目：{}，件号：{}，需求是{}",
            project, part_no, requirement
        ),
        "油品实验室" => format!(
            "Dear,\n\n附件是油品/化学测试申请单，项目：{}，件号：{}，需求是{}",
            project, part_no, requirement
        ),
        "线切割" => format!("Dear Yan,\n\n项目号：{}，需求是{}", project_no, requirement),
        "轴承实验室" => format!("Dear,\n\n项目号：{}，需求是{}", project_no, requirement),
        _ => format!("项目号使用{}，需求是{}", project_no, requirement),
    }
}

/// 主题：`项目 件号 测试名称_需求`（跳过空值/占位符）。
pub fn build_subject(project: &str, part_no: &str, test_name: &str, requirement: &str) -> String {
    let parts: Vec<&str> = [project, part_no, test_name]
        .into_iter()
        .map(|s| s.trim())
        .filter(|p| !p.is_empty() && *p != "未选择" && *p != "未填写")
        .collect();
    let head = parts.join(" ");
    if requirement.is_empty() {
        head
    } else {
        format!("{}_{}", head, requirement)
    }
}

/// 把外部传入的项目信息补全为展示占位符（对应 Python `_get_project_info`）。
pub fn resolve_project_info(
    project: Option<&str>,
    project_no: Option<&str>,
    part_no: Option<&str>,
) -> (String, String, String) {
    let p = project.unwrap_or("").trim();
    let n = project_no.unwrap_or("").trim();
    let part = part_no.unwrap_or("").trim();
    (
        if p.is_empty() { "未选择".into() } else { p.to_string() },
        if n.is_empty() { "未填写".into() } else { n.to_string() },
        if part.is_empty() { "未填写".into() } else { part.to_string() },
    )
}

/// 组装默认邮件数据（历史优先，其次实验室默认值）。
pub fn build_mail_data(
    hist: &EmailHistory,
    lab_name: &str,
    project: &str,
    project_no: &str,
    part_no: &str,
    test_name: &str,
    requirement: &str,
    attachment: Option<String>,
) -> MailData {
    let (d_to, d_cc) = default_to_cc(lab_name);
    let lh = lab_history(hist, lab_name);
    let to = lh.to.first().cloned().unwrap_or_else(|| d_to.to_string());
    let cc = lh.cc.first().cloned().unwrap_or_else(|| d_cc.to_string());
    let req = requirement.trim();
    MailData {
        lab_name: lab_name.to_string(),
        to,
        cc,
        subject: build_subject(project, part_no, test_name, req),
        body: build_content(lab_name, project, project_no, part_no, req),
        attachment,
    }
}

// ==================== 邮件历史（email_history.json） ====================

fn as_string_list(v: Option<&Value>) -> Vec<String> {
    v.and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str())
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string())
                .collect()
        })
        .unwrap_or_default()
}

fn hist_entry(by_lab: &Map<String, Value>, lab_name: &str) -> LabHistory {
    match by_lab.get(lab_name) {
        Some(Value::Object(m)) => LabHistory {
            to: as_string_list(m.get("to")),
            cc: as_string_list(m.get("cc")),
        },
        _ => LabHistory::default(),
    }
}

fn set_hist_entry(by_lab: &mut Map<String, Value>, lab_name: &str, lh: &LabHistory) {
    let mut m = Map::new();
    m.insert(
        "to".into(),
        Value::Array(lh.to.iter().cloned().map(Value::String).collect()),
    );
    m.insert(
        "cc".into(),
        Value::Array(lh.cc.iter().cloned().map(Value::String).collect()),
    );
    by_lab.insert(lab_name.to_string(), Value::Object(m));
}

/// 首次升级：把旧的全局历史按关键词分配到各实验室（对应 Python `load_all_email_history`）。
/// 返回是否有改动。
pub fn ensure_upgraded(hist: &mut EmailHistory) -> bool {
    if hist.by_lab.is_some() {
        return false;
    }
    let mut by_lab = Map::new();
    let bearing_to: Vec<String> = hist
        .to
        .iter()
        .filter(|v| v.to_lowercase().contains("huangdua"))
        .cloned()
        .collect();
    if !bearing_to.is_empty() {
        set_hist_entry(
            &mut by_lab,
            "轴承实验室",
            &LabHistory {
                to: bearing_to,
                cc: hist.cc.clone(),
            },
        );
    }
    let wire_to: Vec<String> = hist
        .to
        .iter()
        .filter(|v| v.to_lowercase().contains("wya"))
        .cloned()
        .collect();
    if !wire_to.is_empty() {
        set_hist_entry(
            &mut by_lab,
            "线切割",
            &LabHistory {
                to: wire_to,
                cc: hist.cc.clone(),
            },
        );
    }
    let mat_to: Vec<String> = hist
        .to
        .iter()
        .filter(|v| v.to_lowercase().contains("zhanjih"))
        .cloned()
        .collect();
    if !mat_to.is_empty() {
        set_hist_entry(
            &mut by_lab,
            "材料实验室",
            &LabHistory {
                to: mat_to,
                cc: hist.cc.clone(),
            },
        );
    }
    hist.by_lab = Some(by_lab);
    true
}

pub fn lab_history(hist: &EmailHistory, lab_name: &str) -> LabHistory {
    hist.by_lab
        .as_ref()
        .map(|m| hist_entry(m, lab_name))
        .unwrap_or_default()
}

/// 推入一条历史：去重后置顶，最多保留 `EMAIL_HISTORY_MAX`(20) 条。
/// key 为 "to" 或 "cc"。
pub fn push_history(hist: &mut EmailHistory, lab_name: &str, key: &str, value: &str) {
    let value = value.trim();
    if value.is_empty() {
        return;
    }
    ensure_upgraded(hist);
    let by_lab = hist.by_lab.get_or_insert_with(Map::new);
    let mut lh = hist_entry(by_lab, lab_name);
    let list = if key == "to" { &mut lh.to } else { &mut lh.cc };
    list.retain(|v| v != value);
    list.insert(0, value.to_string());
    list.truncate(EMAIL_HISTORY_MAX);
    set_hist_entry(by_lab, lab_name, &lh);
}

/// 用给定的完整列表替换某实验室某项历史（删除后保存用）。
pub fn delete_history(hist: &mut EmailHistory, lab_name: &str, key: &str, values: &[String]) {
    ensure_upgraded(hist);
    let by_lab = hist.by_lab.get_or_insert_with(Map::new);
    let mut lh = hist_entry(by_lab, lab_name);
    let list = if key == "to" { &mut lh.to } else { &mut lh.cc };
    *list = values.iter().filter(|v| !v.is_empty()).cloned().collect();
    set_hist_entry(by_lab, lab_name, &lh);
}

pub fn attachment_key(lab_name: &str, project: &str, part_no: &str) -> String {
    format!("{}|{}|{}", lab_name, project, part_no)
}

/// 记录某实验室申请单的导出路径（`<lab>:last` 用于兜底）。
pub fn save_lab_attachment(
    hist: &mut EmailHistory,
    lab_name: &str,
    project: &str,
    part_no: &str,
    path: &str,
) {
    let abs = std::path::absolute(path)
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|_| path.to_string());
    let key = attachment_key(lab_name, project, part_no);
    hist.attachments.insert(key, Value::String(abs.clone()));
    if !lab_name.is_empty() {
        hist.attachments
            .insert(format!("{}:last", lab_name), Value::String(abs));
    }
}

/// 读取已记忆的申请单路径；文件不存在返回 None。
pub fn get_lab_attachment(
    hist: &EmailHistory,
    lab_name: &str,
    project: &str,
    part_no: &str,
) -> Option<String> {
    let key = attachment_key(lab_name, project, part_no);
    let direct = hist.attachments.get(&key).and_then(|v| v.as_str());
    let last = if lab_name.is_empty() {
        None
    } else {
        hist.attachments
            .get(&format!("{}:last", lab_name))
            .and_then(|v| v.as_str())
    };
    direct
        .or(last)
        .filter(|p| !p.is_empty() && std::path::Path::new(p).exists())
        .map(|s| s.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_templates_match_original() {
        assert_eq!(
            build_content("材料实验室", "P600", "PN1", "SN01", "做硬度"),
            "Dear Mr Zhang,\n\n附件是订单，项目：P600，件号：SN01，需求是做硬度"
        );
        assert_eq!(
            build_content("油品实验室", "P600", "PN1", "SN01", "看颗粒"),
            "Dear,\n\n附件是油品/化学测试申请单，项目：P600，件号：SN01，需求是看颗粒"
        );
        assert_eq!(
            build_content("线切割", "P600", "PN1", "SN01", "切开"),
            "Dear Yan,\n\n项目号：PN1，需求是切开"
        );
        assert_eq!(
            build_content("轴承实验室", "P600", "PN1", "SN01", "测游隙"),
            "Dear,\n\n项目号：PN1，需求是测游隙"
        );
        assert_eq!(
            build_content("其他实验室", "P600", "PN1", "SN01", "随便"),
            "项目号使用PN1，需求是随便"
        );
    }

    #[test]
    fn subject_skips_placeholders() {
        assert_eq!(
            build_subject("P600", "SN01", "静扭", "做硬度"),
            "P600 SN01 静扭_做硬度"
        );
        assert_eq!(build_subject("未选择", "SN01", "", "做硬度"), "SN01_做硬度");
        assert_eq!(build_subject("P600", "未填写", "静扭", ""), "P600 静扭");
    }

    #[test]
    fn history_push_dedupes_and_caps() {
        let mut h = EmailHistory::default();
        for i in 0..25 {
            push_history(&mut h, "材料实验室", "to", &format!("u{}@x.com", i));
        }
        let lh = lab_history(&h, "材料实验室");
        assert_eq!(lh.to.len(), EMAIL_HISTORY_MAX);
        assert_eq!(lh.to[0], "u24@x.com");
        push_history(&mut h, "材料实验室", "cc", "a@x.com");
        push_history(&mut h, "材料实验室", "cc", "a@x.com");
        assert_eq!(lab_history(&h, "材料实验室").cc, vec!["a@x.com"]);
    }

    #[test]
    fn upgrade_assigns_global_history_to_labs() {
        let mut h = EmailHistory {
            to: vec!["HuangDua@schaeffler.com".into(), "zhanjih@schaeffler.com".into()],
            cc: vec!["wangycu@schaeffler.com".into()],
            ..Default::default()
        };
        assert!(ensure_upgraded(&mut h));
        assert!(!ensure_upgraded(&mut h));
        assert_eq!(lab_history(&h, "轴承实验室").to, vec!["HuangDua@schaeffler.com"]);
        assert_eq!(lab_history(&h, "材料实验室").cc, vec!["wangycu@schaeffler.com"]);
        assert!(lab_history(&h, "线切割").to.is_empty());
    }

    #[test]
    fn mail_data_uses_history_then_defaults() {
        let mut h = EmailHistory::default();
        let m = build_mail_data(&h, "材料实验室", "P600", "PN1", "SN01", "静扭", "做硬度", None);
        assert_eq!(m.to, "zhanjih@schaeffler.com");
        assert!(m.cc.starts_with("wangycu@schaeffler.com"));
        push_history(&mut h, "材料实验室", "to", "new@x.com");
        let m2 = build_mail_data(&h, "材料实验室", "P600", "PN1", "SN01", "静扭", "做硬度", None);
        assert_eq!(m2.to, "new@x.com");
    }
}