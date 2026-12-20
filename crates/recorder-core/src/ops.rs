//! 领域操作：对内存中的 `Memory` 做增删改（不直接做文件 IO，便于单测）。
//! 文件读写由 `MemoryStore::update_memory` 包裹调用。

use serde::{Deserialize, Serialize};
use serde_json::Map;

use crate::errors::CoreError;
use crate::model::*;
use crate::store::now_millis;

// ==================== 项目列表 / 项目号记忆 ====================

/// 返回自定义项目列表；若 `customProjects` 缺失则从历史数据推导并写入 `Some(...)`。
pub fn custom_projects(mem: &mut Memory) -> Vec<String> {
    if mem.custom_projects.is_none() {
        let mut custom: Vec<String> = Vec::new();
        let mut push = |raw: &str| {
            let p = raw.trim();
            if !p.is_empty()
                && !DEFAULT_PROJECTS.contains(&p)
                && p != OTHER
                && !custom.iter().any(|x| x == p)
            {
                custom.push(p.to_string());
            }
        };
        let keys: Vec<String> = mem.project_numbers.keys().cloned().collect();
        for k in keys {
            push(&k);
        }
        for r in &mem.records {
            push(&r.project);
        }
        mem.custom_projects = Some(custom);
    }
    mem.custom_projects
        .as_ref()
        .map(|v| {
            v.iter()
                .map(|s| s.trim().to_string())
                .filter(|p| !p.is_empty() && !DEFAULT_PROJECTS.contains(&p.as_str()) && p != OTHER)
                .collect()
        })
        .unwrap_or_default()
}

/// 完整项目下拉列表：默认项目 + 自定义 + "其他"。
pub fn all_projects(mem: &mut Memory) -> Vec<String> {
    let mut out: Vec<String> = DEFAULT_PROJECTS.iter().map(|s| s.to_string()).collect();
    out.extend(custom_projects(mem));
    out.push(OTHER.to_string());
    out
}

/// 添加自定义项目（忽略空值、默认项目与"其他"）。
pub fn add_custom_project(mem: &mut Memory, name: &str) -> bool {
    let name = name.trim();
    if name.is_empty() || DEFAULT_PROJECTS.contains(&name) || name == OTHER {
        return false;
    }
    let mut custom = custom_projects(mem);
    if custom.iter().any(|c| c == name) {
        return false;
    }
    custom.push(name.to_string());
    mem.custom_projects = Some(custom);
    true
}

/// 删除自定义项目，同时清除其记忆的项目号。
pub fn remove_custom_project(mem: &mut Memory, name: &str) -> bool {
    let name = name.trim();
    if name.is_empty() {
        return false;
    }
    let mut custom = custom_projects(mem);
    let Some(pos) = custom.iter().position(|c| c == name) else {
        return false;
    };
    custom.remove(pos);
    mem.custom_projects = Some(custom);
    mem.project_numbers.remove(name);
    true
}

/// 记忆项目号（空值表示忘记）。返回 true 表示"已记忆"提示应显示。
/// 若项目为自定义项目则顺带加入自定义项目列表。
pub fn remember_project_no(mem: &mut Memory, project: &str, value: &str) -> bool {
    let proj = project.trim();
    if proj.is_empty() {
        return false;
    }
    if !DEFAULT_PROJECTS.contains(&proj) && proj != OTHER {
        add_custom_project(mem, proj);
    }
    let value = value.trim();
    if !value.is_empty() {
        if mem.project_no(proj) != value {
            mem.project_numbers
                .insert(proj.to_string(), serde_json::Value::String(value.to_string()));
            return true;
        }
        false
    } else {
        mem.project_numbers.remove(proj);
        false
    }
}

// ==================== 去重 / 分类 / 显示名 ====================

/// 启动时合并重复记录（去重键：项目+件号+样品类型+测试名称）。
/// 保留送测记录更多的那条（同数量保留先出现的）；返回是否有改动。
pub fn dedupe_records(mem: &mut Memory) -> bool {
    if mem.records.is_empty() {
        return false;
    }
    let mut merged: Vec<(String, Record)> = Vec::new();
    let mut changed = false;
    for r in mem.records.clone() {
        let k = record_key(&r);
        if let Some(idx) = merged.iter().position(|(sk, _)| *sk == k) {
            changed = true;
            // 保留送测记录更多的；后出现且更多时移到末尾（与 Python 保持一致）
            if r.lab_records.len() > merged[idx].1.lab_records.len() {
                merged.remove(idx);
                merged.push((k, r));
            }
        } else {
            merged.push((k, r));
        }
    }
    if changed {
        mem.records = merged.into_iter().map(|(_, r)| r).collect();
    }
    changed
}

/// 分类规则（对应 Python `_category_for`）：
/// 手动完成 / 拍照+送测+报告 / 拍照+报告 → 已完成；其余 → 进行中。
pub fn category_for_flags(photo: bool, send: bool, report: bool, manually: bool) -> &'static str {
    if manually || (photo && send && report) || (photo && report) {
        CATEGORY_DONE
    } else {
        CATEGORY_DOING
    }
}

pub fn category_for(r: &Record) -> &'static str {
    category_for_flags(
        r.photo,
        r.send,
        r.report,
        r.manually_completed.unwrap_or(false),
    )
}

/// 记录显示名（对应 Python `_make_display`）。
pub fn display_name_for(r: &Record) -> String {
    if r.status == STATUS_FAILED {
        let failure = r
            .failure_note
            .as_deref()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .unwrap_or("失效");
        format!(
            "{}_{}_{}_{}_{}_{}",
            r.project, failure, r.sample_type, r.test_name, r.part_no, r.date
        )
    } else {
        format!(
            "{}_{}_{}_{}_{}",
            r.project, r.sample_type, r.test_name, r.part_no, r.date
        )
    }
}

/// 启动初始化：去重 + 推导自定义项目。返回是否需要写盘。
pub fn init_memory(mem: &mut Memory) -> bool {
    let mut changed = dedupe_records(mem);
    let was_none = mem.custom_projects.is_none();
    let _ = custom_projects(mem);
    changed |= was_none;
    changed
}

// ==================== 主界面表单自动保存 ====================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertOutcome {
    pub record: Record,
    pub created: bool,
}

/// 对应 Python `_upsert_record`：把主界面表单写入 memory。
/// 未填全返回 None。同去重键的已有记录会被就地更新（保留 `lab_records`、`id`、
/// `manually_completed`，以及已知字段之外的扩展字段）。
pub fn upsert_form(mem: &mut Memory, form: &FormInput, _today: &str) -> Option<UpsertOutcome> {
    let f = form.trimmed();
    if !f.is_filled() {
        return None;
    }
    if !DEFAULT_PROJECTS.contains(&f.project.as_str()) && f.project != OTHER {
        add_custom_project(mem, &f.project);
    }
    let fkey = f.failure_img_key();
    let failure_note = mem.failure_note(&fkey).filter(|s| !s.is_empty());
    let rkey = f.record_key_value();
    let existing_idx = mem.records.iter().position(|r| record_key(r) == rkey);
    let (lab_records, id, manually, extra) = match existing_idx {
        Some(i) => {
            let e = &mem.records[i];
            (
                e.lab_records.clone(),
                e.id.clone(),
                Some(e.manually_completed.unwrap_or(false)),
                e.extra.clone(),
            )
        }
        None => (Vec::new(), format!("r{}", now_millis()), None, Map::new()),
    };
    let report_date = if f.report {
        f.report_date.clone()
    } else {
        None
    };
    let mut rec = Record {
        project: f.project,
        part_no: f.part_no,
        sample_type: f.sample_type,
        test_name: f.test_name,
        date: f.date,
        project_no: f.project_no,
        status: f.status,
        failure_note,
        photo: f.photo,
        send: f.send,
        report: f.report,
        report_date,
        lab_records,
        id,
        category: String::new(),
        display_name: String::new(),
        manually_completed: manually,
        extra,
    };
    rec.category = category_for(&rec).to_string();
    rec.display_name = display_name_for(&rec);
    let created = existing_idx.is_none();
    match existing_idx {
        Some(i) => mem.records[i] = rec.clone(),
        None => mem.records.push(rec.clone()),
    }
    Some(UpsertOutcome { record: rec, created })
}

// ==================== 送测记录 ====================

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LabPrefill {
    pub requirement: String,
    pub date: String,
}

/// 主界面送测按钮预填：同记录内最后一次同名实验室的需求与日期。
pub fn lab_prefill(mem: &Memory, form: &FormInput, lab_name: &str) -> Option<LabPrefill> {
    let rkey = form.record_key_value();
    let rec = mem.records.iter().find(|r| record_key(r) == rkey)?;
    rec.lab_records
        .iter()
        .rev()
        .find(|l| l.lab_name == lab_name)
        .map(|l| LabPrefill {
            requirement: l.requirement.clone(),
            date: l.date.clone(),
        })
}

/// 对应 Python `_save_lab_into_record`：向主界面表单对应记录追加一条送测。
/// 无对应记录返回 false（调用方应先 upsert）。
pub fn save_lab_from_form(
    mem: &mut Memory,
    form: &FormInput,
    lab_name: &str,
    requirement: &str,
    lab_date: &str,
    today: &str,
) -> bool {
    let f = form.trimmed();
    if !f.is_filled() {
        return false;
    }
    let rkey = f.record_key_value();
    let Some(rec) = mem.records.iter_mut().find(|r| record_key(r) == rkey) else {
        return false;
    };
    let date = {
        let d = lab_date.trim();
        if d.is_empty() {
            today.to_string()
        } else {
            d.to_string()
        }
    };
    rec.lab_records.push(LabRecord {
        lab_name: lab_name.trim().to_string(),
        requirement: requirement.trim().to_string(),
        date,
        time: today.to_string(),
        ..Default::default()
    });
    true
}

/// 编辑弹窗保存（对应 Python `EditDialog._on_save` + `on_saved`）：
/// 同步送测的 done/done_date/retrieved 字段、重算分类与显示名、写回列表。
pub fn update_record(mem: &mut Memory, record: &Record, today: &str) -> Result<Record, CoreError> {
    if record.id.trim().is_empty() {
        return Err(CoreError::Invalid("记录缺少 id".into()));
    }
    let idx = mem
        .records
        .iter()
        .position(|r| r.id == record.id)
        .ok_or_else(|| CoreError::NotFound(format!("记录不存在：{}", record.id)))?;

    let mut r = record.clone();
    r.project = r.project.trim().to_string();
    r.part_no = r.part_no.trim().to_string();
    r.sample_type = r.sample_type.trim().to_string();
    r.test_name = r.test_name.trim().to_string();
    r.date = r.date.trim().to_string();
    r.project_no = r.project_no.trim().to_string();
    r.status = r.status.trim().to_string();
    r.failure_note = r
        .failure_note
        .as_deref()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    // 报告完成日期：仅勾选报告时保留
    r.report_date = if r.report {
        r.report_date
            .as_deref()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    } else {
        None
    };
    if r.test_name.is_empty() {
        r.test_name = OTHER.to_string();
    }
    if r.project.is_empty() {
        return Err(CoreError::Invalid("项目不能为空".into()));
    }
    if !DEFAULT_PROJECTS.contains(&r.project.as_str()) && r.project != OTHER {
        add_custom_project(mem, &r.project);
    }
    // 同步送测记录（对应 `_sync_lab_rows`）
    for lab in r.lab_records.iter_mut() {
        let done = lab.is_done();
        let done_date = lab
            .done_date
            .as_deref()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| today.to_string());
        lab.done = Some(done);
        lab.done_date = Some(done_date);
        lab.retrieved = Some(lab.is_retrieved());
    }
    r.category = category_for(&r).to_string();
    r.display_name = display_name_for(&r);
    mem.records[idx] = r.clone();
    Ok(r)
}

/// 删除记录（调用方随后需清理失效图片文件，见 `MemoryStore::remove_failure_image`）。
pub fn delete_record(mem: &mut Memory, id: &str) -> Result<Record, CoreError> {
    let idx = mem
        .records
        .iter()
        .position(|r| r.id == id)
        .ok_or_else(|| CoreError::NotFound(format!("记录不存在：{}", id)))?;
    Ok(mem.records.remove(idx))
}

/// 主界面已完成列表点日期胶囊：设置完成日期（报告日期）。
pub fn set_report_date(mem: &mut Memory, id: &str, date: &str) -> Result<Record, CoreError> {
    let rec = mem
        .records
        .iter_mut()
        .find(|r| r.id == id)
        .ok_or_else(|| CoreError::NotFound(format!("记录不存在：{}", id)))?;
    rec.report_date = Some(date.trim().to_string());
    Ok(rec.clone())
}

/// 把记录从"进行中"拖到"已完成"：标记 manually_completed，分类置为已完成，
/// 无报告日期时以今天补齐（对应 Python 拖拽完成）。
pub fn move_to_done(mem: &mut Memory, id: &str, today: &str) -> Result<Record, CoreError> {
    let rec = mem
        .records
        .iter_mut()
        .find(|r| r.id == id)
        .ok_or_else(|| CoreError::NotFound(format!("记录不存在：{}", id)))?;
    rec.manually_completed = Some(true);
    rec.category = CATEGORY_DONE.to_string();
    let need_date = rec
        .report_date
        .as_deref()
        .map(|s| s.trim().is_empty())
        .unwrap_or(true);
    if need_date {
        rec.report_date = Some(today.to_string());
    }
    Ok(rec.clone())
}

/// 撤销拖拽完成：用拖拽前的完整快照精确还原记录（不走 `update_record`，
/// 避免对送测明细的 optional 字段做额外规范化）。
pub fn restore_record(mem: &mut Memory, original: &Record) -> Result<Record, CoreError> {
    let rec = mem
        .records
        .iter_mut()
        .find(|r| r.id == original.id)
        .ok_or_else(|| CoreError::NotFound(format!("记录不存在：{}", original.id)))?;
    *rec = original.clone();
    Ok(rec.clone())
}

/// 送测中窗口"已取回"勾选。
pub fn set_retrieved(mem: &mut Memory, id: &str, lab_index: usize, retrieved: bool) -> Result<(), CoreError> {
    let rec = mem
        .records
        .iter_mut()
        .find(|r| r.id == id)
        .ok_or_else(|| CoreError::NotFound(format!("记录不存在：{}", id)))?;
    let lab = rec
        .lab_records
        .get_mut(lab_index)
        .ok_or_else(|| CoreError::NotFound(format!("送测项不存在：{}#{}", id, lab_index)))?;
    lab.retrieved = Some(retrieved);
    Ok(())
}

/// 取单条记录（编辑弹窗打开时从内存重读，避免编辑到过期快照）。
pub fn find_record<'a>(mem: &'a Memory, id: &str) -> Option<&'a Record> {
    mem.records.iter().find(|r| r.id == id)
}

/// 失效说明保存（主界面选"失效"时）：写 failureNotes 后由调用方再 upsert。
pub fn set_failure_note(mem: &mut Memory, key: &str, note: &str) {
    let n = note.trim();
    if n.is_empty() {
        mem.failure_notes.remove(key);
    } else {
        mem.failure_notes
            .insert(key.to_string(), serde_json::Value::String(n.to_string()));
    }
}

pub fn failure_note(mem: &Memory, key: &str) -> String {
    mem.failure_note(key).unwrap_or_default()
}