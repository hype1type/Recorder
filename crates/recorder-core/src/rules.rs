//! 纯查询规则：完成日期、排序、汇总视图、送测中视图。

use chrono::{Duration, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::model::*;

// ==================== 完成日期 ====================

/// 完成日期：优先报告日期；无报告则取已完成送测的最晚完成日期。
/// 返回 (日期字符串, 来源)；来源为 "report" / "lab" / ""。
pub fn completion_info(r: &Record) -> (String, &'static str) {
    let report_date = r.report_date.as_deref().unwrap_or("").trim();
    if r.report && !report_date.is_empty() {
        return (report_date.to_string(), "report");
    }
    let max_done = r
        .lab_records
        .iter()
        .filter(|l| l.is_done())
        .filter_map(|l| l.done_date.as_deref())
        .filter(|s| !s.trim().is_empty())
        .max();
    match max_done {
        Some(d) => (d.to_string(), "lab"),
        None => (String::new(), ""),
    }
}

// ==================== 主界面列表 ====================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecordCard {
    pub record: Record,
    pub completion_date: String,
    /// "report" | "lab" | ""
    pub completion_source: String,
}

pub fn record_card(r: &Record) -> RecordCard {
    let (date, src) = completion_info(r);
    RecordCard {
        record: r.clone(),
        completion_date: date,
        completion_source: src.to_string(),
    }
}

/// 主界面右侧：进行中（原顺序） + 已完成（按 report_date/date 排序）。
/// `sort_mode`: "time"（默认）| "project"。
pub fn panel_lists(records: &[Record], sort_mode: &str) -> (Vec<Record>, Vec<Record>) {
    let mut progress: Vec<Record> = Vec::new();
    let mut done: Vec<Record> = Vec::new();
    for r in records {
        if r.category == CATEGORY_DONE {
            done.push(r.clone());
        } else {
            progress.push(r.clone());
        }
    }
    if sort_mode == "project" {
        done.sort_by(|a, b| {
            let ka = (
                a.project.clone(),
                a.report_date
                    .clone()
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| a.date.clone()),
                a.date.clone(),
            );
            let kb = (
                b.project.clone(),
                b.report_date
                    .clone()
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| b.date.clone()),
                b.date.clone(),
            );
            ka.cmp(&kb)
        });
    } else {
        done.sort_by(|a, b| {
            let ka = (
                a.report_date
                    .clone()
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| a.date.clone()),
                a.date.clone(),
                a.project.clone(),
            );
            let kb = (
                b.report_date
                    .clone()
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| b.date.clone()),
                b.date.clone(),
                b.project.clone(),
            );
            ka.cmp(&kb)
        });
    }
    (progress, done)
}

// ==================== 汇总视图 ====================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SummaryGroup {
    pub project: String,
    pub total: usize,
    pub photo_count: usize,
    pub lab_count: usize,
    pub report_count: usize,
    pub doing: Vec<RecordCard>,
    pub done: Vec<RecordCard>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SummaryView {
    pub total_records: usize,
    pub photo_count: usize,
    pub lab_count: usize,
    pub report_count: usize,
    pub groups: Vec<SummaryGroup>,
    /// 统计范围起止（用于标题旁展示）；全部时为 None
    pub start: Option<String>,
    pub end: Option<String>,
}

impl SummaryView {
    pub fn empty() -> Self {
        Self {
            total_records: 0,
            photo_count: 0,
            lab_count: 0,
            report_count: 0,
            groups: Vec::new(),
            start: None,
            end: None,
        }
    }
}

/// days: None=全部；Some(1)=昨天；Some(n)=最近 n 天（含今天）。
pub fn summary_bounds(days: Option<u32>, today: NaiveDate) -> Option<(NaiveDate, NaiveDate)> {
    match days {
        None => None,
        Some(1) => {
            let y = today - Duration::days(1);
            Some((y, y))
        }
        Some(n) => {
            let n = n.max(1) as i64;
            Some((today - Duration::days(n - 1), today))
        }
    }
}

pub fn summary_view(mem: &Memory, days: Option<u32>, today: NaiveDate) -> SummaryView {
    let bounds = summary_bounds(days, today);
    let mut rows: Vec<&Record> = mem
        .records
        .iter()
        .filter(|r| match bounds {
            None => true,
            Some((start, end)) => match parse_date(&r.date) {
                Some(d) => d >= start && d <= end,
                None => false,
            },
        })
        .collect();
    rows.sort_by(|a, b| {
        (a.project.as_str(), a.date.as_str()).cmp(&(b.project.as_str(), b.date.as_str()))
    });

    let mut view = SummaryView::empty();
    if let Some((s, e)) = bounds {
        view.start = Some(s.format("%Y-%m-%d").to_string());
        view.end = Some(e.format("%Y-%m-%d").to_string());
    }
    if rows.is_empty() {
        return view;
    }

    // 按项目分组（保持排序后的顺序）。对应 Python `groups.setdefault(r.get('project', '未填写'))`：
    // 只有键缺失才用占位符，空字符串保持为空字符串。
    let mut group_meta: Vec<(String, Vec<&Record>)> = Vec::new();
    for r in &rows {
        let proj = r.project.clone();
        if let Some((_, list)) = group_meta.iter_mut().find(|(p, _)| *p == proj) {
            list.push(r);
        } else {
            group_meta.push((proj, vec![*r]));
        }
    }
    // 分组名按字典序排序（Python `sorted(groups)`）
    group_meta.sort_by(|a, b| a.0.cmp(&b.0));

    let count_labs = |r: &Record| r.lab_records.len();
    view.total_records = rows.len();
    view.photo_count = rows.iter().filter(|r| r.photo).count();
    view.lab_count = rows.iter().map(|r| count_labs(r)).sum();
    view.report_count = rows.iter().filter(|r| r.report).count();

    for (proj, list) in group_meta {
        let mut g = SummaryGroup {
            project: proj,
            total: list.len(),
            photo_count: list.iter().filter(|r| r.photo).count(),
            lab_count: list.iter().map(|r| count_labs(r)).sum(),
            report_count: list.iter().filter(|r| r.report).count(),
            doing: Vec::new(),
            done: Vec::new(),
        };
        for r in list {
            let card = record_card(r);
            if r.category == CATEGORY_DONE {
                g.done.push(card);
            } else {
                g.doing.push(card);
            }
        }
        view.groups.push(g);
    }
    view
}

// ==================== 送测中视图 ====================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingLab {
    /// 在原记录 `lab_records` 中的下标（"已取回"按此下标写回）
    pub index: usize,
    pub lab: LabRecord,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingRecord {
    pub record: Record,
    pub labs: Vec<PendingLab>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingProject {
    pub project: String,
    pub completed: bool,
    pub record_count: usize,
    pub lab_count: usize,
    pub records: Vec<PendingRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SendPendingView {
    pub pending_only: bool,
    pub selected_category: Option<String>,
    pub active: Vec<PendingProject>,
    pub completed: Vec<PendingProject>,
    pub has_completed: bool,
}

/// 判断某送测项是否属于指定待完成分类（对应 Python `_is_pending_lab`）。
pub fn is_pending_lab(lab: &LabRecord, category: Option<&str>) -> bool {
    if lab.is_done() {
        return false;
    }
    let Some(cat) = category else { return true };
    if cat == "其他" {
        return !PENDING_LAB_CATEGORIES
            .iter()
            .any(|(_, lab_name)| *lab_name == lab.lab_name);
    }
    match PENDING_LAB_CATEGORIES.iter().find(|(c, _)| *c == cat) {
        Some((_, lab_name)) => lab.lab_name == *lab_name,
        // 未知分类对应 Python 的 `lab_name in set()` → 恒为 false
        None => false,
    }
}

/// 构建"送测中"窗口数据（对应 Python `SendPendingWindow._build_content`）。
pub fn send_pending_view(mem: &Memory, pending_only: bool, category: Option<&str>) -> SendPendingView {
    let mut view = SendPendingView {
        pending_only,
        selected_category: category.map(|s| s.to_string()),
        active: Vec::new(),
        completed: Vec::new(),
        has_completed: false,
    };

    // 仅保留有送测记录的记录
    let mut rows: Vec<&Record> = mem
        .records
        .iter()
        .filter(|r| {
            !r.lab_records.is_empty()
                && (!pending_only
                    || r.lab_records
                        .iter()
                        .any(|l| is_pending_lab(l, category)))
        })
        .collect();
    rows.sort_by(|a, b| {
        (a.project.as_str(), a.date.as_str()).cmp(&(b.project.as_str(), b.date.as_str()))
    });
    if rows.is_empty() {
        return view;
    }

    // 分组
    let mut groups: Vec<(String, Vec<&Record>)> = Vec::new();
    for r in &rows {
        // 对应 Python `groups.setdefault(r.get('project', '未填写'))`：空字符串保持为空
        let proj = r.project.clone();
        if let Some((_, list)) = groups.iter_mut().find(|(p, _)| *p == proj) {
            list.push(*r);
        } else {
            groups.push((proj, vec![*r]));
        }
    }
    groups.sort_by(|a, b| a.0.cmp(&b.0));

    // 活跃项目 / 已完成项目：项目下全部送测项都 done 才算已完成（按全部 labs 判定，与 Python 一致）
    let mut active_names: Vec<String> = Vec::new();
    let mut completed_names: Vec<String> = Vec::new();
    for (proj, list) in &groups {
        let all_done = list
            .iter()
            .flat_map(|r| r.lab_records.iter())
            .all(|l| l.is_done());
        if all_done {
            completed_names.push(proj.clone());
        } else {
            active_names.push(proj.clone());
        }
    }

    let build_project = |proj: &str, list: &[&Record], completed: bool| -> PendingProject {
        let mut records: Vec<PendingRecord> = Vec::new();
        let mut lab_count = 0usize;
        for r in list {
            if pending_only {
                // 待完成模式：只展示存在未完成送测项的记录（不论分类）
                if !r.lab_records.iter().any(|l| !l.is_done()) {
                    continue;
                }
            }
            let mut labs: Vec<PendingLab> = Vec::new();
            for (i, lab) in r.lab_records.iter().enumerate() {
                if pending_only && !is_pending_lab(lab, category) {
                    continue;
                }
                labs.push(PendingLab {
                    index: i,
                    lab: lab.clone(),
                });
            }
            lab_count += labs.len();
            records.push(PendingRecord {
                record: (*r).clone(),
                labs,
            });
        }
        PendingProject {
            project: proj.to_string(),
            completed,
            record_count: records.len(),
            lab_count,
            records,
        }
    };

    if pending_only {
        for name in &active_names {
            let (_, list) = groups.iter().find(|(p, _)| p == name).unwrap();
            let proj = build_project(name, list, false);
            if !proj.records.is_empty() {
                view.active.push(proj);
            }
        }
    } else {
        for name in &active_names {
            let (_, list) = groups.iter().find(|(p, _)| p == name).unwrap();
            view.active.push(build_project(name, list, false));
        }
        for name in &completed_names {
            let (_, list) = groups.iter().find(|(p, _)| p == name).unwrap();
            view.completed.push(build_project(name, list, true));
        }
        view.has_completed = !view.completed.is_empty();
    }
    view
}