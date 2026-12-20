//! 邮件数据、历史、附件、Outlook / mailto 打开，以及 Word 导出、测量表、QTest。

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use tauri::{AppHandle, State};
use tauri_plugin_clipboard_manager::ClipboardExt;

use recorder_core::email;
use recorder_core::model::*;
use recorder_core::paths;
use recorder_core::wordsheet;

use crate::error::err_str;
use crate::state::AppState;
use crate::win::powershell;

/// 解析项目信息占位符 + 组装邮件数据（附件取自已记忆的申请单）。
#[tauri::command]
pub fn mail_build(
    state: State<'_, AppState>,
    lab_name: String,
    project: Option<String>,
    project_no: Option<String>,
    part_no: Option<String>,
    test_name: Option<String>,
    requirement: String,
) -> Result<MailData, String> {
    let (p, n, part) = email::resolve_project_info(
        project.as_deref(),
        project_no.as_deref(),
        part_no.as_deref(),
    );
    let test = test_name.unwrap_or_default();
    let req = requirement.trim().to_string();
    let hist = state.store.load_email_history().map_err(err_str)?;
    let attachment = email::get_lab_attachment(&hist, &lab_name, &p, &part);
    Ok(email::build_mail_data(
        &hist,
        &lab_name,
        &p,
        &n,
        &part,
        &test,
        &req,
        attachment,
    ))
}

#[tauri::command]
pub fn mail_content(
    lab_name: String,
    project: Option<String>,
    project_no: Option<String>,
    part_no: Option<String>,
    requirement: String,
) -> String {
    let (p, n, part) = email::resolve_project_info(
        project.as_deref(),
        project_no.as_deref(),
        part_no.as_deref(),
    );
    email::build_content(&lab_name, &p, &n, &part, requirement.trim())
}

#[tauri::command]
pub fn mail_history_get(
    state: State<'_, AppState>,
    lab_name: String,
) -> Result<LabHistory, String> {
    let hist = state.store.load_email_history().map_err(err_str)?;
    Ok(email::lab_history(&hist, &lab_name))
}

#[tauri::command]
pub fn mail_history_push(
    state: State<'_, AppState>,
    lab_name: String,
    key: String,
    value: String,
) -> Result<(), String> {
    state
        .store
        .update_email_history(|h| {
            email::push_history(h, &lab_name, &key, &value);
            Ok(())
        })
        .map_err(err_str)
}

#[tauri::command]
pub fn mail_history_delete(
    state: State<'_, AppState>,
    lab_name: String,
    key: String,
    values: Vec<String>,
) -> Result<(), String> {
    state
        .store
        .update_email_history(|h| {
            email::delete_history(h, &lab_name, &key, &values);
            Ok(())
        })
        .map_err(err_str)
}

#[tauri::command]
pub fn mail_attachment_get(
    state: State<'_, AppState>,
    lab_name: String,
    project: String,
    part_no: String,
) -> Result<Option<String>, String> {
    let hist = state.store.load_email_history().map_err(err_str)?;
    Ok(email::get_lab_attachment(&hist, &lab_name, &project, &part_no))
}

#[tauri::command]
pub fn mail_attachment_save(
    state: State<'_, AppState>,
    lab_name: String,
    project: String,
    part_no: String,
    path: String,
) -> Result<(), String> {
    if !Path::new(&path).exists() {
        return Err(format!("附件文件不存在：\n{}", path));
    }
    state
        .store
        .update_email_history(|h| {
            email::save_lab_attachment(h, &lab_name, &project, &part_no, &path);
            Ok(())
        })
        .map_err(err_str)
}

fn percent_encode(s: &str, keep: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        let c = *b as char;
        if c.is_ascii_alphanumeric() || "-_.~".contains(c) || keep.contains(c) {
            out.push(c);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

/// 打开邮件：有附件走 Outlook COM；无附件走系统默认 mailto。
#[tauri::command]
pub async fn mail_open(mail: MailData) -> Result<(), String> {
    if let Some(att) = mail.attachment.as_deref().filter(|s| !s.trim().is_empty()) {
        if !Path::new(att).exists() {
            return Err(format!("附件文件不存在：\n{}", att));
        }
        let att = att.to_string();
        let mail = mail.clone();
        tauri::async_runtime::spawn_blocking(move || {
            powershell::run_script(
                powershell::OUTLOOK_COMPOSE_SCRIPT,
                &[
                    ("REC_TO", mail.to.trim()),
                    ("REC_CC", mail.cc.trim()),
                    ("REC_SUBJECT", &mail.subject),
                    ("REC_BODY", &mail.body),
                    ("REC_ATTACH", &att),
                ],
                Duration::from_secs(30),
            )
            .map(|_| ())
            .map_err(|e| format!("无法通过 Outlook 打开邮件：\n\n{}", e))
        })
        .await
        .map_err(|e| format!("邮件任务失败：{}", e))?
    } else {
        let mut url = format!("mailto:{}", percent_encode(mail.to.trim(), "@;+."));
        let mut params: Vec<String> = Vec::new();
        if !mail.cc.trim().is_empty() {
            params.push(format!("cc={}", percent_encode(mail.cc.trim(), "@;+.")));
        }
        params.push(format!(
            "subject={}",
            percent_encode(&mail.subject, "")
        ));
        params.push(format!("body={}", percent_encode(&mail.body, "")));
        url.push('?');
        url.push_str(&params.join("&"));
        tauri_plugin_opener::open_url(url, None::<&str>)
            .map_err(|e| format!("无法打开系统邮件客户端：{}", e))
    }
}

/// 打开 .msg 并在其后生成回复窗口，正文开头插入回复内容。失败时由前端回退（剪贴板+打开文件+提示）。
#[tauri::command]
pub async fn msg_reply_open(msg_path: String, reply_content: String) -> Result<(), String> {
    if !Path::new(&msg_path).exists() {
        return Err(format!("邮件文件不存在：\n{}", msg_path));
    }
    tauri::async_runtime::spawn_blocking(move || {
        powershell::run_script(
            powershell::OUTLOOK_REPLY_SCRIPT,
            &[
                ("REC_MSG_PATH", msg_path.as_str()),
                ("REC_REPLY_CONTENT", reply_content.as_str()),
            ],
            Duration::from_secs(30),
        )
        .map(|_| ())
        .map_err(|e| format!("无法通过 Outlook 创建回复：\n\n{}", e))
    })
    .await
    .map_err(|e| format!("回复邮件任务失败：{}", e))?
}

// ==================== Word 申请单 ====================

#[tauri::command]
pub fn word_default_name(
    is_oil: bool,
    project: String,
    first_test_item: String,
    receive_date: String,
) -> String {
    wordsheet::default_filename(is_oil, &project, &first_test_item, &receive_date)
}

/// 填充 Word 模板到 `out_path`，返回写入的绝对路径。
#[tauri::command]
pub async fn word_export(
    state: State<'_, AppState>,
    data: WordRequestData,
    out_path: String,
) -> Result<String, String> {
    let paths = state.store.paths().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let (template, name) = if data.is_oil {
            (paths.oil_template_path(), OIL_TEMPLATE_NAME)
        } else {
            (paths.word_template_path(), WORD_TEMPLATE_NAME)
        };
        if !template.exists() {
            return Err(format!("未找到模板：\n{}", name));
        }
        let out = Path::new(&out_path);
        if let Some(parent) = out.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("创建输出目录失败：{}", e))?;
            }
        }
        wordsheet::fill_docx(&template, out, &data).map_err(err_str)?;
        let abs = std::path::absolute(out)
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| out_path.clone());
        Ok(abs)
    })
    .await
    .map_err(|e| format!("导出任务失败：{}", e))?
}

// ==================== 测量申请表（复制文本 + 打开 Excel） ====================

#[tauri::command]
pub async fn measurement_open(
    app: AppHandle,
    state: State<'_, AppState>,
    content: String,
) -> Result<(), String> {
    let form = state.store.paths().measurement_form_path();
    if !form.exists() {
        return Err(format!("未找到测量实验室申请表：\n{}", MEASUREMENT_FORM_NAME));
    }
    app.clipboard()
        .write_text(content)
        .map_err(|e| format!("写入剪贴板失败：{}", e))?;
    let form_str = form.to_string_lossy().to_string();
    tauri::async_runtime::spawn_blocking(move || {
        powershell::run_script(
            powershell::EXCEL_OPEN_SCRIPT,
            &[("REC_FORM_PATH", form_str.as_str())],
            Duration::from_secs(30),
        )
        .map(|_| ())
        .map_err(|e| format!("无法通过 Excel 打开测量实验室申请表。\n\n{}", e))
    })
    .await
    .map_err(|e| format!("Excel 任务失败：{}", e))?
}

// ==================== QTest ====================

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[tauri::command]
pub fn qtest_open(
    state: State<'_, AppState>,
    project: String,
    test_name: String,
    part_no: String,
    date: String,
) -> Result<(), String> {
    let paths = state.store.paths();
    let exe = paths.qtest_executable_path();
    if !exe.exists() {
        return Err(format!("未找到 QTest 程序：\n{}", exe.display()));
    }
    let template_dir = paths.template_dir().to_string_lossy().to_string();
    let full_name = format!("{}_{}", test_name, part_no);
    let mut cmd = Command::new(&exe);
    cmd.current_dir(exe.parent().unwrap_or_else(|| Path::new(".")))
        .env("QTEST_DAILY_PROJECT", &project)
        .env("QTEST_DAILY_TEST_NAME", &test_name)
        .env("QTEST_DAILY_PART_NO", &part_no)
        .env("QTEST_DAILY_FULL_NAME", &full_name)
        .env("QTEST_DAILY_TEMPLATE_DIR", &template_dir)
        .env("QTEST_DAILY_DATE", &date);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.spawn()
        .map_err(|e| format!("无法启动 QTest：\n{}", e))?;
    Ok(())
}

// ==================== 路径工具 ====================

#[tauri::command]
pub fn path_exists(path: String) -> bool {
    !path.trim().is_empty() && Path::new(&path).exists()
}

#[tauri::command]
pub fn open_path(path: String) -> Result<(), String> {
    tauri_plugin_opener::open_path(&path, None::<&str>)
        .map_err(|e| format!("无法打开路径：\n{}\n{}", path, e))
}

#[allow(dead_code)]
fn _uses(_: &paths::StorePaths) {}