//! Recorder 领域核心。
//!
//! 本 crate **不依赖 Tauri、不依赖 UI**，所有业务规则、数据结构、
//! memory.json / email_history.json 的读写都集中在这里。
//! 换一个入口（Tauri 命令、CLI、测试）行为必须完全一致。

pub mod email;
pub mod errors;
pub mod excel;
pub mod export;
pub mod filename;
pub mod model;
pub mod ocr;
pub mod ops;
pub mod paths;
pub mod rules;
pub mod store;
pub mod wordsheet;

pub use errors::CoreError;
pub use model::*;
pub use store::MemoryStore;