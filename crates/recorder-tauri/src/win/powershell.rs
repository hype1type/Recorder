//! 通过 `powershell -EncodedCommand` 调 Windows 能力（Outlook COM、Excel COM、Windows.Media.Ocr）。
//! 参数一律走环境变量，避免中文/引号/换行的转义问题；输出按 UTF-8 解码。

use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use base64::Engine;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn encode_ps(script: &str) -> String {
    let utf16: Vec<u16> = script.encode_utf16().collect();
    let mut bytes = Vec::with_capacity(utf16.len() * 2);
    for u in utf16 {
        bytes.extend_from_slice(&u.to_le_bytes());
    }
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// 运行 PowerShell 脚本，带超时；返回 stdout（UTF-8 宽松解码，已 trim）。
pub fn run_script(
    script: &str,
    envs: &[(&str, &str)],
    timeout: Duration,
) -> Result<String, String> {
    // 所有脚本统一先切 stdout 为 UTF-8（Windows PowerShell 5.1 默认按 OEM 代码页输出，会乱码）
    let full = format!(
        "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8\n{}",
        script
    );
    let encoded = encode_ps(&full);
    let mut cmd = Command::new("powershell");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-EncodedCommand",
        &encoded,
    ]);
    for (k, v) in envs {
        cmd.env(k, v);
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = cmd.spawn().map_err(|e| format!("无法启动 PowerShell：{e}"))?;
    // 读取管道放到线程，避免子进程输出塞满管道卡住 wait
    let mut stdout_pipe = child.stdout.take();
    let mut stderr_pipe = child.stderr.take();
    let out_handle = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(p) = stdout_pipe.as_mut() {
            let _ = p.read_to_end(&mut buf);
        }
        buf
    });
    let err_handle = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(p) = stderr_pipe.as_mut() {
            let _ = p.read_to_end(&mut buf);
        }
        buf
    });

    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {
                if start.elapsed() > timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!("PowerShell 执行超时（{} 秒）", timeout.as_secs()));
                }
                std::thread::sleep(Duration::from_millis(40));
            }
            Err(e) => return Err(format!("等待 PowerShell 失败：{e}")),
        }
    };
    let out = out_handle.join().unwrap_or_default();
    let err = err_handle.join().unwrap_or_default();
    let stdout = String::from_utf8_lossy(&out).trim().to_string();
    let stderr = String::from_utf8_lossy(&err).trim().to_string();
    if !status.success() {
        let detail = if !stderr.is_empty() { stderr } else { stdout.clone() };
        return Err(format!("PowerShell 执行失败：{detail}"));
    }
    Ok(stdout)
}

// ==================== Outlook ====================

/// 创建并显示 Outlook 新邮件（带附件）。参数：REC_TO/REC_CC/REC_SUBJECT/REC_BODY/REC_ATTACH
pub const OUTLOOK_COMPOSE_SCRIPT: &str = r#"[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$ErrorActionPreference = 'Stop'
$outlook = New-Object -ComObject Outlook.Application
$m = $outlook.CreateItem(0)
$m.To = $env:REC_TO
$m.CC = $env:REC_CC
$m.Subject = $env:REC_SUBJECT
$m.Body = $env:REC_BODY
$m.Attachments.Add($env:REC_ATTACH) | Out-Null
$m.Display()
"#;

/// 打开 .msg 并生成回复窗口（正文开头插入回复内容）。
/// 参数：REC_MSG_PATH / REC_REPLY_CONTENT
pub const OUTLOOK_REPLY_SCRIPT: &str = r#"[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$ErrorActionPreference = 'Stop'
$outlook = New-Object -ComObject Outlook.Application
$msg = $outlook.Session.OpenSharedItem($env:REC_MSG_PATH)
try { $reply = $msg.ReplyAll() } catch { $reply = $msg.Reply() }
$existing = $reply.Body
if ($null -eq $existing) { $existing = '' }
$reply.Body = $env:REC_REPLY_CONTENT + "`n`n" + $existing
$reply.Display()
try { $msg.Close(1) } catch {}
"#;

// ==================== Excel ====================

/// 打开（或复用已打开的）测量申请表并激活。参数：REC_FORM_PATH
pub const EXCEL_OPEN_SCRIPT: &str = r#"[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$ErrorActionPreference = 'Stop'
try {
    $excel = [Runtime.InteropServices.Marshal]::GetActiveObject('Excel.Application')
} catch {
    $excel = New-Object -ComObject Excel.Application
}
$full = [IO.Path]::GetFullPath($env:REC_FORM_PATH)
$target = $full.ToLower()
$wb = $null
foreach ($cand in $excel.Workbooks) {
    try {
        if ([IO.Path]::GetFullPath($cand.FullName).ToLower() -eq $target) { $wb = $cand; break }
    } catch {}
}
if ($null -eq $wb) { $wb = $excel.Workbooks.Open($full) }
$excel.Visible = $true
$wb.Activate()
if ($wb.Windows.Count -gt 0) { $wb.Windows.Item(1).Activate() }
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_ps_utf16le() {
        let enc = encode_ps("a中");
        let raw = base64::engine::general_purpose::STANDARD.decode(enc).unwrap();
        assert_eq!(raw, vec![b'a', 0, 0x2d, 0x4e]);
    }

    #[test]
    fn runs_simple_script_with_env() {
        let out = run_script(
            r#"Write-Output ("你好-" + $env:REC_TEST)"#,
            &[("REC_TEST", "世界")],
            Duration::from_secs(20),
        )
        .unwrap();
        assert_eq!(out, "你好-世界");
    }
}