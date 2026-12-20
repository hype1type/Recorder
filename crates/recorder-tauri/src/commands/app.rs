//! 全局状态与项目记忆相关命令。

use std::collections::BTreeMap;

use serde::Serialize;
use tauri::{AppHandle, State};

use recorder_core::model::*;
use recorder_core::ops;
use recorder_core::MemoryStore;

use crate::error::err_str;
use crate::state::AppState;

/// 主界面右侧列表 + 项目下拉的轻量快照。
#[derive(Debug, Clone, Serialize)]
pub struct Snapshot {
    pub records: Vec<Record>,
    pub projects: Vec<String>,
    #[serde(rename = "projectNumbers")]
    pub project_numbers: BTreeMap<String, String>,
}

pub fn snapshot_of(store: &MemoryStore) -> Result<Snapshot, String> {
    store
        .update_memory(|m| {
            let records = m.records.clone();
            let projects = ops::all_projects(m);
            let project_numbers = m
                .project_numbers
                .iter()
                .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
                .collect();
            Ok(Snapshot {
                records,
                projects,
                project_numbers,
            })
        })
        .map_err(err_str)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bootstrap {
    pub data_dir: String,
    pub msg_dir: String,
    pub projects: Vec<String>,
    pub project_numbers: BTreeMap<String, String>,
    pub test_names: Vec<String>,
    pub sample_types: Vec<String>,
    pub lab_names: Vec<String>,
    /// [[短名, 全名], ...]
    pub lab_short_buttons: Vec<[String; 2]>,
    pub result_labs: Vec<String>,
    pub statuses: Vec<String>,
    pub pending_categories: Vec<String>,
    pub report_types: Vec<String>,
    pub sample_conditions: Vec<String>,
    pub word_max_samples: usize,
    pub email_history_max: usize,
    pub week: Vec<String>,
}

#[tauri::command]
pub fn app_bootstrap(app: AppHandle, state: State<'_, AppState>) -> Result<Bootstrap, String> {
    let store = state.store.clone();
    let paths = store.paths();
    let projects = store
        .update_memory(|m| Ok(ops::all_projects(m)))
        .map_err(err_str)?;
    let project_numbers = store
        .read_memory(|m| {
            m.project_numbers
                .iter()
                .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
                .collect::<BTreeMap<String, String>>()
        })
        .map_err(err_str)?;
    // 数据目录也写进日志，排障时一眼看到程序到底在用哪份 memory.json
    let _ = &app;
    crate::logging::write_line(
        "INFO",
        &format!("bootstrap data_dir={}", paths.dir.display()),
    );
    Ok(Bootstrap {
        data_dir: paths.dir.to_string_lossy().to_string(),
        msg_dir: paths.msg_dir().to_string_lossy().to_string(),
        projects,
        project_numbers,
        test_names: TEST_NAMES.iter().map(|s| s.to_string()).collect(),
        sample_types: SAMPLE_TYPES.iter().map(|s| s.to_string()).collect(),
        lab_names: LAB_NAMES.iter().map(|s| s.to_string()).collect(),
        lab_short_buttons: LAB_SHORT_BUTTONS
            .iter()
            .map(|(a, b)| [a.to_string(), b.to_string()])
            .collect(),
        result_labs: LAB_RESULT_LABS.iter().map(|s| s.to_string()).collect(),
        statuses: vec![STATUS_ACTIVE.to_string(), STATUS_FAILED.to_string()],
        pending_categories: {
            let mut v: Vec<String> = PENDING_LAB_CATEGORIES
                .iter()
                .map(|(c, _)| c.to_string())
                .collect();
            v.push("其他".to_string());
            v
        },
        report_types: REPORT_TYPES.iter().map(|s| s.to_string()).collect(),
        sample_conditions: SAMPLE_CONDITIONS.iter().map(|s| s.to_string()).collect(),
        word_max_samples: WORD_MAX_SAMPLES,
        email_history_max: EMAIL_HISTORY_MAX,
        week: WEEK.iter().map(|s| s.to_string()).collect(),
    })
}

#[tauri::command]
pub fn snapshot(state: State<'_, AppState>) -> Result<Snapshot, String> {
    snapshot_of(&state.store)
}

#[tauri::command]
pub fn record_get(state: State<'_, AppState>, id: String) -> Result<Record, String> {
    let mem = state.store.load_memory().map_err(err_str)?;
    ops::find_record(&mem, &id)
        .cloned()
        .ok_or_else(|| format!("记录不存在：{}", id))
}

/// 记忆项目号；返回 true 表示值发生了变化（前端显示"项目号已记忆"）。
#[tauri::command]
pub fn project_no_remember(
    state: State<'_, AppState>,
    project: String,
    value: String,
) -> Result<bool, String> {
    state
        .store
        .update_memory(|m| Ok(ops::remember_project_no(m, &project, &value)))
        .map_err(err_str)
}

#[tauri::command]
pub fn project_custom_add(state: State<'_, AppState>, name: String) -> Result<Snapshot, String> {
    state
        .store
        .update_memory(|m| {
            ops::add_custom_project(m, &name);
            Ok(())
        })
        .map_err(err_str)?;
    snapshot_of(&state.store)
}

#[tauri::command]
pub fn project_custom_remove(state: State<'_, AppState>, name: String) -> Result<Snapshot, String> {
    state
        .store
        .update_memory(|m| {
            ops::remove_custom_project(m, &name);
            Ok(())
        })
        .map_err(err_str)?;
    snapshot_of(&state.store)
}

#[tauri::command]
pub fn failure_note_get(state: State<'_, AppState>, form: FormInput) -> Result<String, String> {
    let key = form.failure_img_key();
    state
        .store
        .read_memory(|m| ops::failure_note(m, &key))
        .map_err(err_str)
}

/// 主界面选择"失效"并填写说明：先写 failureNotes，再按表单自动保存。
#[tauri::command]
pub fn form_set_failure(
    state: State<'_, AppState>,
    form: FormInput,
    note: String,
) -> Result<Option<ops::UpsertOutcome>, String> {
    let key = form.failure_img_key();
    let today = today_str();
    state
        .store
        .update_memory(|m| {
            ops::set_failure_note(m, &key, &note);
            Ok(ops::upsert_form(m, &form, &today))
        })
        .map_err(err_str)
}