use std::fmt;

/// 领域层统一错误。命令层把它映射为 `String` 展示给用户。
#[derive(Debug)]
pub enum CoreError {
    Io(String),
    /// 数据文件损坏 / 不是合法 JSON 对象（拒绝在其上覆盖写）
    Corrupt(String),
    NotFound(String),
    Invalid(String),
    Template(String),
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CoreError::Io(m) => write!(f, "文件读写失败：{}", m),
            CoreError::Corrupt(m) => write!(f, "数据文件无法解析：{}", m),
            CoreError::NotFound(m) => write!(f, "未找到：{}", m),
            CoreError::Invalid(m) => write!(f, "参数不合法：{}", m),
            CoreError::Template(m) => write!(f, "模板处理失败：{}", m),
        }
    }
}

impl std::error::Error for CoreError {}

impl From<std::io::Error> for CoreError {
    fn from(e: std::io::Error) -> Self {
        CoreError::Io(e.to_string())
    }
}

impl From<serde_json::Error> for CoreError {
    fn from(e: serde_json::Error) -> Self {
        CoreError::Corrupt(e.to_string())
    }
}