//! 记录编辑 / 删除 / 拖拽完成 / 失效图片 / 导出。

use std::collections::HashMap;
use std::path::Path;

use base64::Engine;
use serde::Deserialize;
use tauri::State;

use recorder_core::excel;
use recorder_core::export::{self, ExportResult};
use recorder_core::model::*;
use recorder_core::ops;

use crate::error::err_str;
use crate::state::AppState;

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "mode", rename_all = "camelCase")]
pub enum ImageAction {
    /// 不变
    Keep,
    /// 删除已有图片
    Clear,
    /// 新粘贴的图片（PNG/JPEG 等 base64，前端 canvas 已缩到 640 以内）
    Set { #[serde(rename = "dataBase64")] data_base64: String },
}

fn decode_base64_image(data: &str) -> Result<Vec<u8>, String> {
    let raw = match data.find(";base64,") {
        Some(idx) => &data[idx + ";base64,".len()..],
        None => data,
    };
    base64::engine::general_purpose::STANDARD
        .decode(raw.trim())
        .map_err(|e| format!("图片数据解码失败：{}", e))
}

/// 把前端传来的图片转成与原版一致的 JPEG（RGB，最长边 ≤640，质量 70）。
pub fn encode_failure_jpeg(data_base64: &str) -> Result<Vec<u8>, String> {
    let bytes = decode_base64_image(data_base64)?;
    let img = image::load_from_memory(&bytes).map_err(|e| format!("无法识别图片：{}", e))?;
    let (w, h) = (img.width(), img.height());
    let img = if w > 640 || h > 640 {
        img.thumbnail(640, 640)
    } else {
        img
    };
    let rgb = img.to_rgb8();
    let mut out: Vec<u8> = Vec::new();
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 70);
    enc.encode(
        rgb.as_raw(),
        rgb.width(),
        rgb.height(),
        image::ExtendedColorType::Rgb8,
    )
    .map_err(|e| format!("JPEG 编码失败：{}", e))?;
    Ok(out)
}

/// 编辑弹窗保存（对应 Python `EditDialog._on_save` + on_saved + `_persist_fail_img`）。
/// 在同一个写锁闭包里完成：更新记录 → 处理失效图片 → 写盘。
#[tauri::command]
pub fn record_save(
    state: State<'_, AppState>,
    record: Record,
    image_action: ImageAction,
) -> Result<Record, String> {
    let jpeg: Option<Option<Vec<u8>>> = match &image_action {
        ImageAction::Keep => None,
        ImageAction::Clear => Some(None),
        ImageAction::Set { data_base64 } => Some(Some(encode_failure_jpeg(data_base64)?)),
    };
    let today = today_str();
    let store = state.store.clone();
    let saved = store
        .update_memory(|m| {
            let saved = ops::update_record(m, &record, &today)?;
            if let Some(jpeg_opt) = jpeg.as_ref() {
                let key = failure_img_key(&saved);
                store.persist_failure_image(m, &key, jpeg_opt.as_deref())?;
            }
            Ok(saved)
        })
        .map_err(err_str)?;
    crate::logging::write_line(
        "INFO",
        &format!("record_save id={} display={}", saved.id, saved.display_name),
    );
    Ok(saved)
}

/// 删除记录（同时清理其失效图片文件与登记）。
#[tauri::command]
pub fn record_delete(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let store = state.store.clone();
    store
        .update_memory(|m| {
            let rec = ops::delete_record(m, &id)?;
            store.remove_failure_image(m, &rec);
            Ok(())
        })
        .map_err(err_str)
}

#[tauri::command]
pub fn record_set_report_date(
    state: State<'_, AppState>,
    id: String,
    date: String,
) -> Result<Record, String> {
    state
        .store
        .update_memory(|m| ops::set_report_date(m, &id, &date))
        .map_err(err_str)
}

#[tauri::command]
pub fn record_move_to_done(state: State<'_, AppState>, id: String) -> Result<Record, String> {
    let today = today_str();
    state
        .store
        .update_memory(|m| ops::move_to_done(m, &id, &today))
        .map_err(err_str)
}

/// 撤销拖拽完成：用拖拽前快照精确还原记录。
#[tauri::command]
pub fn record_restore(state: State<'_, AppState>, record: Record) -> Result<Record, String> {
    state
        .store
        .update_memory(|m| ops::restore_record(m, &record))
        .map_err(err_str)
}

/// 读取记录的失效图片，返回 `data:image/jpeg;base64,...`；无图返回 None。
#[tauri::command]
pub fn failure_image_get(
    state: State<'_, AppState>,
    record: Record,
) -> Result<Option<String>, String> {
    let mem = state.store.load_memory().map_err(err_str)?;
    let key = failure_img_key(&record);
    let Some(path) = state.store.failure_image_path(&mem, &key) else {
        return Ok(None);
    };
    let Ok(bytes) = std::fs::read(&path) else {
        return Ok(None);
    };
    let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
    Ok(Some(format!("data:image/jpeg;base64,{}", b64)))
}

/// 导出单条记录的文件夹结构（重活走 spawn_blocking）。
#[tauri::command]
pub async fn record_export(
    state: State<'_, AppState>,
    id: String,
    base_dir: String,
) -> Result<ExportResult, String> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mem = store.load_memory().map_err(err_str)?;
        let rec = ops::find_record(&mem, &id)
            .cloned()
            .ok_or_else(|| format!("记录不存在：{}", id))?;
        export::export_record(Path::new(&base_dir), &rec)
            .map_err(|e| export::export_error_hint(&e.to_string()))
    })
    .await
    .map_err(|e| format!("导出任务失败：{}", e))?
}

/// 导出指定记录为 Excel 工作簿（记录汇总 + 送测明细两个工作表）。
/// `ids` 的顺序即导出顺序；后台重新读取 memory.json，确保导出的是最新数据。
#[tauri::command]
pub async fn record_export_excel(
    state: State<'_, AppState>,
    ids: Vec<String>,
    out_path: String,
) -> Result<String, String> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mem = store.load_memory().map_err(err_str)?;
        let by_id: HashMap<&str, &Record> =
            mem.records.iter().map(|r| (r.id.as_str(), r)).collect();
        let records: Vec<Record> = ids
            .iter()
            .filter_map(|id| by_id.get(id.as_str()).copied().cloned())
            .collect();
        let saved = excel::export_records_excel(Path::new(&out_path), &records)
            .map_err(|e| export::export_error_hint(&e.to_string()))?;
        let path_str = saved.to_string_lossy().to_string();
        crate::logging::write_line(
            "INFO",
            &format!("record_export_excel count={} path={}", records.len(), path_str),
        );
        Ok(path_str)
    })
    .await
    .map_err(|e| format!("导出任务失败：{}", e))?
}