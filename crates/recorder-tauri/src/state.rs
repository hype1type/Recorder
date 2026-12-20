use std::collections::HashMap;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

use recorder_core::MemoryStore;

/// 独立窗口（汇总 / 送测中）启动时由后端登记，前端按 label 拉取。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum WindowContext {
    #[serde(rename_all = "camelCase")]
    Summary { label: String, days: Option<u32> },
    #[serde(rename_all = "camelCase")]
    SendPending,
}

/// 截图窗口打开期间暂存的整屏截图。
pub struct SnipperShot {
    pub png: Vec<u8>,
    pub image: image::RgbaImage,
}

pub struct AppState {
    pub store: Arc<MemoryStore>,
    pub window_ctx: Mutex<HashMap<String, WindowContext>>,
    pub snipper: Mutex<Option<SnipperShot>>,
    pub summary_count: std::sync::atomic::AtomicUsize,
    pub seq: AtomicU64,
}

impl AppState {
    pub fn new(store: Arc<MemoryStore>) -> Self {
        Self {
            store,
            window_ctx: Mutex::new(HashMap::new()),
            snipper: Mutex::new(None),
            summary_count: std::sync::atomic::AtomicUsize::new(0),
            seq: AtomicU64::new(1),
        }
    }
}