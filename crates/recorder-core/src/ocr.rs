//! 截图 OCR 的纯逻辑部分：Windows.Media.Ocr 的 PowerShell 脚本与文本规范化。
//! 截图 / 图片裁剪 / 调用 PowerShell 在 `recorder-tauri` 适配层完成。

/// 全角 → 半角（NFKC 的核心可打印 ASCII 部分）并去掉所有空白字符：
/// Windows OCR 常把汉字逐字、或字母与数字之间用空格隔开，件号等字段不需要空格，
/// 因此空格 / 换行 / 制表符 / 全角空格 / 零宽字符一律删除。
pub fn normalize_ocr_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        let c = match ch as u32 {
            0xFF01..=0xFF5E => char::from_u32(ch as u32 - 0xFEE0).unwrap_or(ch),
            _ => ch,
        };
        if c.is_whitespace() || matches!(c, '\u{200B}' | '\u{FEFF}') {
            continue;
        }
        out.push(c);
    }
    out
}

/// 生成调用 Windows.Media.Ocr 的 PowerShell 脚本（与 Python 原版逻辑一致）。
pub fn windows_ocr_ps_script(image_path: &str) -> String {
    let escaped = image_path.replace('\'', "''");
    format!(
        r#"[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$asTask = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {{ $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' }})[0]

Function AwaitTask($op, $type) {{
    $m = $asTask.MakeGenericMethod($type)
    $t = $m.Invoke($null, @($op))
    $t.Wait(-1) | Out-Null
    return $t.Result
}}

[Windows.Storage.StorageFile, Windows.Storage, ContentType = WindowsRuntime] | Out-Null
[Windows.Media.Ocr.OcrEngine, Windows.Foundation, ContentType = WindowsRuntime] | Out-Null
[Windows.Graphics.Imaging.BitmapDecoder, Windows.Graphics.Imaging, ContentType = WindowsRuntime] | Out-Null

$p = [System.IO.Path]::GetFullPath('{path}')
$file = AwaitTask ([Windows.Storage.StorageFile]::GetFileFromPathAsync($p)) ([Windows.Storage.StorageFile])
$stream = AwaitTask ($file.OpenAsync([Windows.Storage.FileAccessMode]::Read)) ([Windows.Storage.Streams.IRandomAccessStream])
$decoder = AwaitTask ([Windows.Graphics.Imaging.BitmapDecoder]::CreateAsync($stream)) ([Windows.Graphics.Imaging.BitmapDecoder])
$bitmap = AwaitTask ($decoder.GetSoftwareBitmapAsync()) ([Windows.Graphics.Imaging.SoftwareBitmap])

$engine = [Windows.Media.Ocr.OcrEngine]::TryCreateFromUserProfileLanguages()
if ($engine -eq $null) {{
    $lang = [Windows.Globalization.Language, Windows.Foundation, ContentType = WindowsRuntime]::new("en-US")
    $engine = [Windows.Media.Ocr.OcrEngine]::TryCreateFromLanguage($lang)
}}

$ocrResult = AwaitTask ($engine.RecognizeAsync($bitmap)) ([Windows.Media.Ocr.OcrResult])
Write-Output $ocrResult.Text
"#,
        path = escaped
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_fullwidth_and_drops_all_whitespace() {
        assert_eq!(normalize_ocr_text("  ＮＲ－１２３ \r\n  ABC\t "), "NR-123ABC");
        assert_eq!(normalize_ocr_text("a　　b"), "ab");
        assert_eq!(normalize_ocr_text("重 汽 _ 内 部"), "重汽_内部");
        assert_eq!(normalize_ocr_text("N R 0 0 1 2/16 #"), "NR0012/16#");
        assert_eq!(normalize_ocr_text("NR\u{00A0}001\u{200B}"), "NR001");
        assert_eq!(normalize_ocr_text(""), "");
        assert_eq!(normalize_ocr_text("\n\t "), "");
    }

    #[test]
    fn ps_script_escapes_single_quote() {
        let s = windows_ocr_ps_script("C:/it's/a.png");
        assert!(s.contains("C:/it''s/a.png"));
    }
}