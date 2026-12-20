//! Recorder Tauri 壳层：状态初始化、插件、窗口生命周期、命令注册。
//! 领域规则一律在 `recorder-core`，这里只做组装与 Windows 适配。

mod commands;
mod error;
mod logging;
mod state;
mod win;

use std::sync::atomic::Ordering;
use std::sync::Arc;

use tauri::{Manager, WindowEvent};

use recorder_core::ops;
use recorder_core::paths;
use recorder_core::MemoryStore;

use crate::state::AppState;

/// 解析数据目录：`RECORDER_HOME` > `<exe_dir>/dist/memory.json` > 向上查找 `memory.json` / `data/memory.json` > exe 目录。
fn data_dir_for_app() -> std::path::PathBuf {
    // 开发模式下 current_exe 在 target/debug，需要以源码树为基准；release 下以 exe 所在目录为基准。
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    let manifest_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let env_home = std::env::var("RECORDER_HOME").ok();
    // 开发时优先从 crates/recorder-tauri 向上找（命中仓库根的 data/memory.json）
    if let Some(dir) = env_home.as_deref().filter(|s| !s.trim().is_empty()) {
        return paths::resolve_data_dir(&exe_dir, Some(dir));
    }
    let from_manifest = paths::resolve_data_dir(&manifest_dir, None);
    if from_manifest.join("memory.json").exists() {
        return from_manifest;
    }
    paths::resolve_data_dir(&exe_dir, None)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(main) = app.get_webview_window("main") {
                let _ = main.unminimize();
                let _ = main.show();
                let _ = main.set_focus();
            }
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .setup(|app| {
            let data_dir = data_dir_for_app();
            logging::init(&data_dir);
            logging::write_line("INFO", &format!("启动 data_dir={}", data_dir.display()));
            let store = Arc::new(MemoryStore::new(data_dir));
            let _ = store
                .update_memory(|m| Ok(ops::init_memory(m)))
                .map_err(|e| logging::write_line("ERROR", &format!("init memory 失败：{}", e)));
            let state = AppState::new(store);
            app.manage(state);
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::Destroyed = event {
                let label = window.label().to_string();
                let app = window.app_handle().clone();
                let state = app.state::<AppState>();
                if label == "main" {
                    logging::write_line("INFO", "主窗口关闭，退出程序");
                    app.exit(0);
                    return;
                }
                if label == "snipper" {
                    // 截图窗被 Alt+F4 等方式关闭：丢弃暂存截图
                    let mut guard = state.snipper.lock().unwrap_or_else(|p| p.into_inner());
                    *guard = None;
                    return;
                }
                let removed = {
                    let mut map = state.window_ctx.lock().unwrap_or_else(|p| p.into_inner());
                    map.remove(&label).is_some()
                };
                if removed {
                    let prev = state.summary_count.fetch_sub(1, Ordering::SeqCst);
                    if prev <= 1 {
                        state.summary_count.store(0, Ordering::SeqCst);
                        if let Some(main) = app.get_webview_window("main") {
                            let _ = main.unminimize();
                            let _ = main.show();
                            let _ = main.set_focus();
                        }
                    }
                }
            }
        })
        .invoke_handler(commands::handler())
        .run(tauri::generate_context!())
        .expect("error while running recorder");
}