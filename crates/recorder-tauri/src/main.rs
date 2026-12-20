// 发布版不弹出 Windows 控制台窗口
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    recorder_tauri_lib::run();
}