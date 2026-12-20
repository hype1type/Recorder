/// 把任意名称转成合法文件夹名（与 Python `safe_folder_name` 一致）：
/// 去掉换行/制表符，非法字符替换为 `-`，去掉结尾的点与空格，并限制长度。
pub fn safe_folder_name(name: &str, fallback: &str, maxlen: usize) -> String {
    let cleaned: String = name
        .chars()
        .filter(|c| *c != '\r' && *c != '\n' && *c != '\t')
        .map(|c| match c {
            '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '-',
            _ => c,
        })
        .collect();
    let mut s = cleaned.trim().trim_end_matches('.').trim().to_string();
    if s.chars().count() > maxlen {
        let cut: String = s.chars().take(maxlen).collect();
        s = cut
            .trim_end_matches(|c| c == ' ' || c == '.' || c == '-')
            .to_string();
    }
    if s.is_empty() {
        fallback.to_string()
    } else {
        s
    }
}

/// 默认上限 110（导出文件夹名用）。
pub fn safe_folder_name_default(name: &str, fallback: &str) -> String {
    safe_folder_name(name, fallback, 110)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_illegal_and_trims() {
        assert_eq!(
            safe_folder_name("a/b:c*d?e\"f<g>h|i", "x", 110),
            "a-b-c-d-e-f-g-h-i"
        );
        assert_eq!(safe_folder_name("  name.  ", "x", 110), "name");
        assert_eq!(safe_folder_name("a\nb\tc", "x", 110), "abc");
        assert_eq!(safe_folder_name("  ...  ", "fallback", 110), "fallback");
    }

    #[test]
    fn truncates_without_trailing_punct() {
        let s = safe_folder_name("abcdefghijklmnop.....qrst", "x", 10);
        assert!(s.chars().count() <= 10);
        assert!(!s.ends_with('.') && !s.ends_with('-') && !s.ends_with(' '));
    }
}