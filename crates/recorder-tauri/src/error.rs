use std::fmt::Display;

/// 命令层统一错误类型：Tauri 2 要求 `Result<T, String>` 的 Err 可序列化。
pub fn err_str<E: Display>(e: E) -> String {
    e.to_string()
}