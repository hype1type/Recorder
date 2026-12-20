//! 主界面表单自动保存与送测快捷按钮相关命令。

use tauri::State;

use recorder_core::model::*;
use recorder_core::ops::{self, LabPrefill, UpsertOutcome};

use crate::error::err_str;
use crate::state::AppState;

#[tauri::command]
pub fn form_upsert(
    state: State<'_, AppState>,
    form: FormInput,
) -> Result<Option<UpsertOutcome>, String> {
    let today = today_str();
    state
        .store
        .update_memory(|m| Ok(ops::upsert_form(m, &form, &today)))
        .map_err(err_str)
}

#[tauri::command]
pub fn lab_prefill(
    state: State<'_, AppState>,
    form: FormInput,
    lab_name: String,
) -> Result<Option<LabPrefill>, String> {
    let mem = state.store.load_memory().map_err(err_str)?;
    Ok(ops::lab_prefill(&mem, &form, &lab_name))
}

#[tauri::command]
pub fn lab_add_from_form(
    state: State<'_, AppState>,
    form: FormInput,
    lab_name: String,
    requirement: String,
    date: String,
) -> Result<bool, String> {
    let today = today_str();
    state
        .store
        .update_memory(|m| {
            Ok(ops::save_lab_from_form(
                m,
                &form,
                &lab_name,
                &requirement,
                &date,
                &today,
            ))
        })
        .map_err(err_str)
}