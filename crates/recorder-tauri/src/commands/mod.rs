//! Tauri 命令层：只做参数解包、调用 recorder-core、返回 `Result<T, String>`。
//! 约定：命令名 `<域>_<动作>`；重活/COM/PowerShell 必须 async + spawn_blocking。

pub mod app;
pub mod form;
pub mod labs;
pub mod mail;
pub mod records;
pub mod windows;

use tauri::ipc::Invoke;

/// 具体到 `Wry` 运行时：命令里直接写 `AppHandle`（不带泛型）也能匹配 `CommandArg`。
/// 若以后要支持多运行时，再把各命令签名改为 `app: AppHandle<R>` 并把这里改回泛型。
pub fn handler() -> impl Fn(Invoke<tauri::Wry>) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        app::app_bootstrap,
        app::snapshot,
        app::record_get,
        app::project_no_remember,
        app::project_custom_add,
        app::project_custom_remove,
        app::failure_note_get,
        app::form_set_failure,
        form::form_upsert,
        form::lab_prefill,
        form::lab_add_from_form,
        records::record_save,
        records::record_delete,
        records::record_set_report_date,
        records::record_move_to_done,
        records::record_restore,
        records::failure_image_get,
        records::record_export,
        records::record_export_excel,
        labs::panel_query,
        labs::summary_query,
        labs::send_pending_query,
        labs::send_pending_set_retrieved,
        labs::open_window,
        labs::window_context,
        mail::mail_build,
        mail::mail_content,
        mail::mail_history_get,
        mail::mail_history_push,
        mail::mail_history_delete,
        mail::mail_attachment_get,
        mail::mail_attachment_save,
        mail::mail_open,
        mail::msg_reply_open,
        mail::word_default_name,
        mail::word_export,
        mail::measurement_open,
        mail::qtest_open,
        mail::path_exists,
        mail::open_path,
        windows::snipper_capture,
        windows::snipper_image,
        windows::snipper_finish,
        windows::snipper_cancel,
    ]
}