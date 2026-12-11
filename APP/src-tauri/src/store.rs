//! Lưu danh sách provider vào `%APPDATA%\com.apikey.app\providers.json`.
//! Key trong file luôn là blob DPAPI, không bao giờ là plaintext.

use crate::{crypto, float::FloatConfig, Provider};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Default, Serialize, Deserialize)]
struct FileData {
    #[serde(default)]
    active: Option<String>,
    #[serde(default)]
    providers: Vec<Provider>,
    /// Lựa chọn "khởi động cùng Windows". `None` = chưa từng chọn (mặc định bật).
    #[serde(default)]
    autostart: Option<bool>,
    /// Cấu hình popup nổi. `None` = chưa từng lưu (dùng mặc định).
    #[serde(default)]
    float_usage: Option<FloatConfig>,
}

pub struct Loaded {
    pub providers: Vec<Provider>,
    pub active: Option<String>,
    pub autostart: Option<bool>,
    pub float_usage: Option<FloatConfig>,
}

pub fn load(path: &Path) -> Loaded {
    let empty = Loaded {
        providers: Vec::new(),
        active: None,
        autostart: None,
        float_usage: None,
    };
    let Ok(text) = std::fs::read_to_string(path) else {
        return empty;
    };
    let Ok(mut data) = serde_json::from_str::<FileData>(&text) else {
        return empty;
    };
    for p in &mut data.providers {
        p.key = crypto::decrypt(&p.key);
        p.pat = crypto::decrypt(&p.pat);
    }
    // active trỏ tới provider đã bị xoá thì bỏ.
    if let Some(id) = &data.active {
        if !data.providers.iter().any(|p| &p.id == id) {
            data.active = None;
        }
    }
    Loaded {
        providers: data.providers,
        active: data.active,
        autostart: data.autostart,
        float_usage: data.float_usage,
    }
}

pub fn save(
    path: &Path,
    providers: &[Provider],
    active: Option<&str>,
    autostart: Option<bool>,
    float_usage: Option<&FloatConfig>,
) -> Result<(), String> {
    let mut stored = providers.to_vec();
    for p in &mut stored {
        p.key = crypto::encrypt(&p.key);
        p.pat = crypto::encrypt(&p.pat);
    }
    let data = FileData {
        active: active.map(|s| s.to_string()),
        providers: stored,
        autostart,
        float_usage: float_usage.cloned(),
    };
    let text = serde_json::to_string_pretty(&data).map_err(|e| e.to_string())?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("Không tạo được thư mục cấu hình: {e}"))?;
    }
    atomic_write(path, &text)
}

/// Ghi qua file tạm rồi đổi tên, để crash giữa chừng không làm hỏng file cũ.
pub fn atomic_write(path: &Path, text: &str) -> Result<(), String> {
    let tmp = path.with_file_name(format!(
        "{}.tmp",
        path.file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("settings.json")
    ));
    std::fs::write(&tmp, text).map_err(|e| format!("Không ghi được file tạm: {e}"))?;
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("Không ghi đè được {}: {e}", path.display())
    })
}
