//! 截屏 OCR：主窗发起 → 全屏 snipper 窗口框选 → 后端裁剪 + Windows.Media.Ocr → 事件回传主窗。

use std::io::Cursor;
use std::path::PathBuf;
use std::time::Duration;

use base64::Engine;
use image::{DynamicImage, RgbaImage};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};

use recorder_core::ocr;

use crate::state::{AppState, SnipperShot};
use crate::win::{powershell, screenshot};

#[derive(Debug, Clone, Serialize)]
pub struct OcrResultPayload {
    pub text: String,
}

fn temp_png_path(tag: &str) -> PathBuf {
    let ms = recorder_core::store::now_millis();
    std::env::temp_dir().join(format!("recorder_ocr_{}_{}.png", tag, ms))
}

fn close_snipper(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("snipper") {
        let _ = win.close();
    }
}

/// 执行 Windows OCR：原图失败则灰度 + 自动对比度 + 放大后重试（对应 Python `ocr_recognize_text`）。
pub fn ocr_image(img: RgbaImage) -> String {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return String::new();
    }
    let run_file = |path: &PathBuf| -> String {
        let script = ocr::windows_ocr_ps_script(&path.to_string_lossy());
        // Windows PowerShell 5.1 控制台默认编码可能不是 UTF-8，脚本内部已设置输出编码
        powershell::run_script(&script, &[], Duration::from_secs(20)).unwrap_or_default()
    };

    // 第一次：原图
    let tmp1 = temp_png_path("raw");
    let mut raw = String::new();
    if image::save_buffer(
        &tmp1,
        img.as_raw(),
        w,
        h,
        image::ExtendedColorType::Rgba8,
    )
    .is_ok()
    {
        raw = run_file(&tmp1);
    }
    let _ = std::fs::remove_file(&tmp1);

    if raw.trim().is_empty() {
        // 第二次：灰度 + autocontrast + 放大 scale = clamp(round(120/h), 2, 3)
        let scale = ((120.0 / (h.max(1) as f64)).round() as i64).clamp(2, 3) as u32;
        let dynimg = DynamicImage::ImageRgba8(img);
        let gray = dynimg.to_luma8();
        let mut lo: u8 = 255;
        let mut hi: u8 = 0;
        for p in gray.pixels() {
            let v = p.0[0];
            if v < lo {
                lo = v;
            }
            if v > hi {
                hi = v;
            }
        }
        let span = (hi as i32 - lo as i32).max(1);
        let mut enhanced = gray.clone();
        for p in enhanced.pixels_mut() {
            let v = p.0[0] as i32;
            let mapped = ((v - lo as i32) * 255 + span / 2) / span;
            let m = mapped.clamp(0, 255) as u8;
            p.0 = [m];
        }
        let scaled = image::imageops::resize(
            &enhanced,
            w.saturating_mul(scale),
            h.saturating_mul(scale),
            image::imageops::FilterType::Lanczos3,
        );
        let tmp2 = temp_png_path("enh");
        // 灰度图转 RGB8 再存 PNG（Windows OCR 对灰度 PNG 兼容性一般，与原版 PIL convert('L')→RGB 一致）
        let scaled_rgb = DynamicImage::ImageLuma8(scaled).to_rgb8();
        if image::save_buffer(
            &tmp2,
            scaled_rgb.as_raw(),
            scaled_rgb.width(),
            scaled_rgb.height(),
            image::ExtendedColorType::Rgb8,
        )
        .is_ok()
        {
            raw = run_file(&tmp2);
        }
        let _ = std::fs::remove_file(&tmp2);
    }
    ocr::normalize_ocr_text(&raw)
}

/// 主窗调用：截取主屏 → 暂存 → 打开全屏无边框 snipper 窗口。
#[tauri::command]
pub async fn snipper_capture(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("snipper") {
        let _ = win.set_focus();
        return Ok(());
    }
    let img = tauri::async_runtime::spawn_blocking(screenshot::capture_primary)
        .await
        .map_err(|e| format!("截图任务失败：{}", e))??;
    let mut png: Vec<u8> = Vec::new();
    img.write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|e| format!("截图编码失败：{}", e))?;
    {
        let mut guard = state.snipper.lock().unwrap_or_else(|p| p.into_inner());
        *guard = Some(SnipperShot { png, image: img });
    }
    // 新窗口必须沿用主窗口 URL（同一份内嵌产物、同一 origin）；自己拼 App("index.html")
    // 在 custom-protocol 下会加载不出来 → 全屏白窗。
    let url = app
        .get_webview_window("main")
        .and_then(|w| w.url().ok())
        .map(WebviewUrl::External)
        .unwrap_or_else(|| WebviewUrl::App("index.html".into()));
    let built = WebviewWindowBuilder::new(&app, "snipper", url)
        .title("截图识别")
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .fullscreen(true)
        .build();
    if let Err(e) = built {
        let mut guard = state.snipper.lock().unwrap_or_else(|p| p.into_inner());
        *guard = None;
        return Err(format!("打开截图窗口失败：{}", e));
    }
    Ok(())
}

/// snipper 窗口加载背景图（PNG data URL）。
#[tauri::command]
pub fn snipper_image(state: State<'_, AppState>) -> Result<String, String> {
    let guard = state.snipper.lock().unwrap_or_else(|p| p.into_inner());
    let shot = guard
        .as_ref()
        .ok_or_else(|| "截图已失效，请重新截图".to_string())?;
    let b64 = base64::engine::general_purpose::STANDARD.encode(&shot.png);
    Ok(format!("data:image/png;base64,{}", b64))
}

/// 框选结束：(x, y, w, h) 为截图图片像素坐标（左上角为原点）。
/// 小于 6px 视为取消；否则关闭窗口、通知主窗"识别中"，后台 OCR 后事件回传结果。
#[tauri::command]
pub fn snipper_finish(
    app: AppHandle,
    state: State<'_, AppState>,
    x: i64,
    y: i64,
    w: i64,
    h: i64,
) -> Result<(), String> {
    let shot = {
        let mut guard = state.snipper.lock().unwrap_or_else(|p| p.into_inner());
        guard.take()
    };
    let Some(shot) = shot else {
        close_snipper(&app);
        return Ok(());
    };
    close_snipper(&app);
    // 小于 6px 视为误触/取消（对应 Python 框选过小直接忽略，不提示）
    if w < 6 || h < 6 {
        return Ok(());
    }
    let (iw, ih) = (shot.image.width() as i64, shot.image.height() as i64);
    let x0 = x.clamp(0, iw.max(0));
    let y0 = y.clamp(0, ih.max(0));
    let x1 = (x + w).clamp(0, iw);
    let y1 = (y + h).clamp(0, ih);
    let cw = (x1 - x0) as u32;
    let ch = (y1 - y0) as u32;
    if cw == 0 || ch == 0 {
        return Ok(());
    }
    let crop = image::imageops::crop_imm(&shot.image, x0 as u32, y0 as u32, cw, ch).to_image();
    drop(shot);

    let _ = app.emit("part-ocr-start", ());
    let app2 = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let text = ocr_image(crop);
        let _ = app2.emit("part-ocr-result", OcrResultPayload { text });
    });
    Ok(())
}

/// Esc / 右键 / 窗口关闭：丢弃截图。
#[tauri::command]
pub fn snipper_cancel(app: AppHandle, state: State<'_, AppState>) {
    {
        let mut guard = state.snipper.lock().unwrap_or_else(|p| p.into_inner());
        *guard = None;
    }
    close_snipper(&app);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ocr_empty_image_returns_empty() {
        // 空白图不崩溃；结果取决于系统 OCR（可能为空）
        let img = RgbaImage::from_pixel(40, 20, image::Rgba([255, 255, 255, 255]));
        let _ = ocr_image(img);
    }
}