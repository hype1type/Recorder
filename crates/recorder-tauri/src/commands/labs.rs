//! 汇总窗口 / 送测中窗口的数据查询与独立窗口创建。

use std::sync::atomic::Ordering;
use std::sync::Arc;

use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder};

use recorder_core::ops;
use recorder_core::rules::{self, SendPendingView, SummaryView};

use serde::Serialize;
use recorder_core::model::Record;

use crate::error::err_str;
use crate::state::{AppState, WindowContext};

/// 主界面右侧两块列表（排序规则在 core::rules::panel_lists）。
#[derive(Debug, Clone, Serialize)]
pub struct PanelView {
    pub progress: Vec<Record>,
    pub done: Vec<Record>,
}

#[tauri::command]
pub fn panel_query(state: State<'_, AppState>, sort_mode: String) -> Result<PanelView, String> {
    let mem = state.store.load_memory().map_err(err_str)?;
    let (progress, done) = rules::panel_lists(&mem.records, &sort_mode);
    Ok(PanelView { progress, done })
}

fn today() -> chrono::NaiveDate {
    chrono::Local::now().date_naive()
}

/// 新窗口沿用主窗口的 URL（同一份内嵌产物、同一 origin）。
/// 不能自己拼 `WebviewUrl::App("index.html")`：custom-protocol 下资源协议只认根路径，
/// 拼出来的新窗口会停在空白页（CarRe 也踩过同样的坑）。
fn same_url(app: &AppHandle) -> WebviewUrl {
    app.get_webview_window("main")
        .and_then(|w| w.url().ok())
        .map(WebviewUrl::External)
        .unwrap_or_else(|| WebviewUrl::App("index.html".into()))
}

#[tauri::command]
pub fn summary_query(state: State<'_, AppState>, days: Option<u32>) -> Result<SummaryView, String> {
    let mem = state.store.load_memory().map_err(err_str)?;
    Ok(rules::summary_view(&mem, days, today()))
}

#[tauri::command]
pub fn send_pending_query(
    state: State<'_, AppState>,
    pending_only: bool,
    category: Option<String>,
) -> Result<SendPendingView, String> {
    let mem = state.store.load_memory().map_err(err_str)?;
    Ok(rules::send_pending_view(
        &mem,
        pending_only,
        category.as_deref(),
    ))
}

/// 送测中窗口勾选/取消"已取回"：写回后直接返回刷新后的视图。
#[tauri::command]
pub fn send_pending_set_retrieved(
    state: State<'_, AppState>,
    record_id: String,
    lab_index: usize,
    retrieved: bool,
    pending_only: bool,
    category: Option<String>,
) -> Result<SendPendingView, String> {
    state
        .store
        .update_memory(|m| {
            ops::set_retrieved(m, &record_id, lab_index, retrieved)?;
            Ok(rules::send_pending_view(
                m,
                pending_only,
                category.as_deref(),
            ))
        })
        .map_err(err_str)
}

/// 打开独立窗口：`kind = "summary"`（label 为 '全部'/'一个月'/…）或 `"send-pending"`。
/// `summary` 每次新建唯一 label `summary-<n>`；`send-pending` 单例。
/// 打开后主窗口最小化（最后一个汇总窗口关闭时由 lib.rs 恢复）。
///
/// **必须是 `async`**：`WebviewWindowBuilder::build()` 会把建窗任务投递到主线程再等它回来；
/// 同步 command 就跑在主线程上，等自己会死锁 —— 表现是窗口标题/边框出来了但内容区全白
/// （停在 about:blank），前端 invoke 永不返回。CarRe 的 `open_image_window` 也有同样的注释。
#[tauri::command]
pub async fn open_window(
    app: AppHandle,
    state: State<'_, AppState>,
    kind: String,
    label: String,
    days: Option<u32>,
) -> Result<String, String> {
    if kind == "send-pending" {
        if let Some(w) = app.get_webview_window("send-pending") {
            let _ = w.unminimize();
            let _ = w.set_focus();
            return Ok("send-pending".to_string());
        }
    }
    let seq = state.seq.fetch_add(1, Ordering::Relaxed);
    let win_label = if kind == "send-pending" {
        "send-pending".to_string()
    } else {
        format!("summary-{}", seq)
    };
    let ctx = if kind == "send-pending" {
        WindowContext::SendPending
    } else {
        WindowContext::Summary {
            label: label.clone(),
            days,
        }
    };
    let title = if kind == "send-pending" {
        "送测中".to_string()
    } else {
        format!("汇总 - {}", label)
    };
    {
        let mut map = state.window_ctx.lock().unwrap_or_else(|p| p.into_inner());
        map.insert(win_label.clone(), ctx);
    }
    let built = WebviewWindowBuilder::new(&app, &win_label, same_url(&app))
        .title(title)
        .inner_size(760.0, 560.0)
        .min_inner_size(580.0, 420.0)
        .decorations(false)
        .shadow(false)
        .transparent(true)
        .center()
        .build();
    let win = match built {
        Ok(w) => w,
        Err(e) => {
            let mut map = state.window_ctx.lock().unwrap_or_else(|p| p.into_inner());
            map.remove(&win_label);
            return Err(format!("打开窗口失败：{}", e));
        }
    };
    state.summary_count.fetch_add(1, Ordering::SeqCst);
    let _ = win.set_focus();
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.minimize();
    }
    crate::logging::write_line("INFO", &format!("open_window {}", win_label));
    Ok(win_label)
}

/// 窗口前端按自己的 label 拉取启动参数。
#[tauri::command]
pub fn window_context(
    state: State<'_, AppState>,
    label: String,
) -> Result<Option<WindowContext>, String> {
    let map = state.window_ctx.lock().unwrap_or_else(|p| p.into_inner());
    Ok(map.get(&label).cloned())
}

/// 供测试/调试：当前打开着的汇总类窗口数量。
pub fn _summary_count(app_state: &AppState) -> usize {
    app_state.summary_count.load(Ordering::SeqCst)
}

#[allow(dead_code)]
fn _keep_arc(_: Arc<AppState>) {}