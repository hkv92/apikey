mod crypto;
mod devlog;
mod float;
mod probe;
mod settings;
mod store;
mod tray;
mod usage;

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt;

/// Tham số gắn vào mục khởi động cùng Windows: app chạy thẳng xuống tray, không mở cửa sổ.
const HIDDEN_ARG: &str = "--hidden";

/// Mặc định kiểm tra số dư và request cuối mỗi 5 giây.
fn default_usage_interval_secs() -> u64 {
    5
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Provider {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    /// Khi lưu xuống đĩa, trường này là blob DPAPI. Khi ra khỏi backend là plaintext.
    #[serde(default)]
    pub key: String,
    /// Personal Access Token để đọc số dư/lịch sử (chỉ provider hỗ trợ, ví dụ Vilao).
    /// Cũng được mã hoá DPAPI khi lưu xuống đĩa.
    #[serde(default)]
    pub pat: String,
    /// Số dư và request cuối đã lấy được; giữ nguyên khi mở lại app.
    #[serde(default)]
    pub usage_balance: Option<f64>,
    #[serde(default)]
    pub usage_last: Option<usage::UsageLast>,
    /// Khoảng thời gian kiểm tra số dư và request cuối, tính bằng giây.
    #[serde(default = "default_usage_interval_secs")]
    pub usage_interval_secs: u64,
    #[serde(default)]
    pub base_url: String,
    /// ANTHROPIC_MODEL
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub sonnet: String,
    #[serde(default)]
    pub opus: String,
    #[serde(default)]
    pub haiku: String,
    /// ANTHROPIC_DEFAULT_FABLE_MODEL
    #[serde(default)]
    pub fable: String,
    /// Cache danh sách model đã lấy, để dropdown vẫn còn sau khi khởi động lại.
    #[serde(default)]
    pub models: Vec<String>,
}

pub struct AppState {
    pub providers: Mutex<Vec<Provider>>,
    pub active: Mutex<Option<String>>,
    /// Lựa chọn khởi động cùng Windows (mặc định bật ở lần chạy đầu).
    pub autostart: Mutex<bool>,
    /// Cấu hình cửa sổ nổi hiển thị số dư.
    pub float: Mutex<float::FloatConfig>,
    /// Lúc popup nổi hiện gần nhất; `None` = đang ẩn.
    pub float_shown_at: Mutex<Option<std::time::Instant>>,
    pub settings_path: PathBuf,
    pub store_path: PathBuf,
}

#[derive(Serialize)]
pub struct Snapshot {
    providers: Vec<Provider>,
    active: Option<String>,
    settings_path: String,
}

#[derive(Serialize)]
pub struct ApplyResult {
    settings_path: String,
    backup: Option<String>,
}

/// Bỏ hậu tố `[1M]` khỏi tên model đã lưu từ trước (dữ liệu cũ còn dính).
fn clean_models(mut p: Provider) -> Provider {
    p.model = probe::clean_model(&p.model);
    p.sonnet = probe::clean_model(&p.sonnet);
    p.opus = probe::clean_model(&p.opus);
    p.haiku = probe::clean_model(&p.haiku);
    p.fable = probe::clean_model(&p.fable);
    p.models = p.models.iter().map(|m| probe::clean_model(m)).collect();
    p
}

pub(crate) fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// Dùng chung cho nút "Áp dụng" trên UI và menu tray.
pub(crate) fn apply_inner(
    app: &AppHandle,
    state: &AppState,
    providers: &[Provider],
    id: &str,
) -> Result<ApplyResult, String> {
    // Số dư do backend giữ; danh sách từ giao diện không ghi đè để mốc so sánh không lùi.
    let mut merged = providers.to_vec();
    {
        let current = state.providers.lock().unwrap();
        for p in merged.iter_mut() {
            if let Some(old) = current.iter().find(|x| x.id == p.id) {
                p.usage_balance = old.usage_balance;
                p.usage_last = old.usage_last.clone();
            }
        }
    }
    let providers: &[Provider] = &merged;

    let provider = providers
        .iter()
        .find(|p| p.id == id)
        .cloned()
        .ok_or_else(|| "Không tìm thấy provider".to_string())?;

    if provider.base_url.trim().is_empty() {
        return Err("Chưa nhập Base URL".into());
    }
    if provider.key.trim().is_empty() {
        return Err("Chưa nhập API key".into());
    }
    if settings::env_pairs(&provider)
        .iter()
        .any(|(k, v)| k.ends_with("_MODEL") && v.is_empty())
    {
        return Err("Chọn model cho ít nhất một slot trước khi áp dụng".into());
    }

    let backup = settings::apply(&state.settings_path, &provider)?;
    let active = Some(provider.id.clone());
    let autostart = Some(*state.autostart.lock().unwrap());
    let config = state.float.lock().unwrap().clone();

    store::save(
        &state.store_path,
        providers,
        active.as_deref(),
        autostart,
        Some(&config),
    )?;
    *state.providers.lock().unwrap() = providers.to_vec();
    *state.active.lock().unwrap() = active.clone();

    if let Err(e) = tray::rebuild(app, providers, active.as_deref()) {
        devlog::log_dev!("apikey: cập nhật tray lỗi: {e}");
    }
    float::reset_after_switch(app, state);
    let _ = app.emit("state-changed", ());

    Ok(ApplyResult {
        settings_path: state.settings_path.display().to_string(),
        backup,
    })
}

#[tauri::command]
fn load_state(state: State<'_, AppState>) -> Snapshot {
    Snapshot {
        providers: state.providers.lock().unwrap().clone(),
        active: state.active.lock().unwrap().clone(),
        settings_path: state.settings_path.display().to_string(),
    }
}

#[tauri::command]
fn save_state(
    app: AppHandle,
    state: State<'_, AppState>,
    mut providers: Vec<Provider>,
) -> Result<(), String> {
    let mut active = state.active.lock().unwrap().clone();
    // Provider đang dùng bị xoá thì bỏ luôn trạng thái active.
    if let Some(id) = &active {
        if !providers.iter().any(|p| &p.id == id) {
            active = None;
        }
    }
    // Số dư do backend giữ; giao diện không ghi đè để mốc so sánh không bị lùi.
    {
        let current = state.providers.lock().unwrap();
        for p in providers.iter_mut() {
            if let Some(old) = current.iter().find(|x| x.id == p.id) {
                p.usage_balance = old.usage_balance;
                p.usage_last = old.usage_last.clone();
            }
        }
    }
    let config = state.float.lock().unwrap().clone();
    store::save(
        &state.store_path,
        &providers,
        active.as_deref(),
        Some(*state.autostart.lock().unwrap()),
        Some(&config),
    )?;
    *state.providers.lock().unwrap() = providers.clone();
    *state.active.lock().unwrap() = active.clone();
    tray::rebuild(&app, &providers, active.as_deref()).map_err(|e| e.to_string())?;
    Ok(())
}

/// Trạng thái thật của "khởi động cùng Windows" (đọc từ hệ thống, không phải từ bộ nhớ tạm).
#[tauri::command]
fn autostart_enabled(app: AppHandle) -> Result<bool, String> {
    app.autolaunch().is_enabled().map_err(|e| e.to_string())
}

/// Ghi vào registry Run của Windows (qua plugin) rồi lưu lại lựa chọn vào providers.json.
#[tauri::command]
fn set_autostart(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<(), String> {
    let manager = app.autolaunch();
    if enabled {
        manager.enable()
    } else {
        manager.disable()
    }
    .map_err(|e| e.to_string())?;

    let providers = state.providers.lock().unwrap().clone();
    let active = state.active.lock().unwrap().clone();
    let config = state.float.lock().unwrap().clone();
    store::save(
        &state.store_path,
        &providers,
        active.as_deref(),
        Some(enabled),
        Some(&config),
    )?;
    *state.autostart.lock().unwrap() = enabled;
    Ok(())
}

#[tauri::command]
fn apply_provider(
    app: AppHandle,
    state: State<'_, AppState>,
    providers: Vec<Provider>,
    id: String,
) -> Result<ApplyResult, String> {
    apply_inner(&app, state.inner(), &providers, &id)
}

#[tauri::command]
async fn fetch_models(base_url: String, api_key: String) -> Result<Vec<String>, String> {
    probe::fetch_models(&base_url, &api_key).await
}

/// Số dư tài khoản và request cuối của đúng key đang dùng (hiện hỗ trợ Vilao).
/// Số dư của mọi provider dùng chung PAT giống nhau; request cuối theo từng key.
#[tauri::command]
async fn fetch_usage(
    base_url: String,
    pat: String,
    api_key: String,
    seen: Option<String>,
) -> Result<usage::UsageSummary, String> {
    usage::fetch_usage(&base_url, &pat, &api_key, seen.as_deref()).await
}

#[tauri::command]
fn open_settings_folder(state: State<'_, AppState>) -> Result<(), String> {
    let dir = state
        .settings_path
        .parent()
        .ok_or_else(|| "Không xác định được thư mục settings".to_string())?;
    let _ = std::fs::create_dir_all(dir);

    #[cfg(windows)]
    std::process::Command::new("explorer")
        .arg(dir)
        .spawn()
        .map_err(|e| e.to_string())?;

    #[cfg(not(windows))]
    std::process::Command::new("xdg-open")
        .arg(dir)
        .spawn()
        .map_err(|e| e.to_string())?;

    Ok(())
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            // Lần chạy ẩn (khởi động cùng Windows) không được làm bật cửa sổ đang ẩn.
            if args.iter().any(|arg| arg == HIDDEN_ARG) {
                return;
            }
            show_main(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![HIDDEN_ARG]),
        ))
        .setup(|app| {
            let started_hidden = std::env::args().any(|arg| arg == HIDDEN_ARG);
            let config_dir = app.path().app_config_dir()?;
            std::fs::create_dir_all(&config_dir)?;
            let store_path = config_dir.join("providers.json");
            let settings_path = app.path().home_dir()?.join(".claude").join("settings.json");

            let loaded = store::load(&store_path);
            let mut float_config = loaded.float_usage.clone().unwrap_or_default();
            // Nâng cấu hình popup cũ lên mặc định mới (một lần).
            let float_migrated = float_config.migrate();
            let providers: Vec<Provider> =
                loaded.providers.into_iter().map(clean_models).collect();
            // Chưa từng chọn lần nào thì mặc định bật khởi động cùng Windows và ghi lại lựa chọn.
            let autostart = loaded.autostart.unwrap_or(true);
            app.manage(AppState {
                providers: Mutex::new(providers.clone()),
                active: Mutex::new(loaded.active.clone()),
                autostart: Mutex::new(autostart),
                float: Mutex::new(float_config.clone()),
                float_shown_at: Mutex::new(None),
                settings_path,
                store_path,
            });

            if float_migrated {
                float::persist(app.handle(), &app.state::<AppState>());
            }

            if loaded.autostart.is_none() {
                if let Err(e) = set_autostart(app.handle().clone(), app.state(), autostart) {
                    devlog::log_dev!("apikey: bật khởi động cùng Windows lỗi: {e}");
                }
            }

            // Bản cũ đăng ký khởi động cùng Windows không kèm tham số ẩn; ghi lại để lần
            // khởi động sau app không bật cửa sổ. Chỉ làm ở bản release, tránh đẩy đường
            // dẫn exe của bản dev vào registry.
            #[cfg(not(debug_assertions))]
            if autostart {
                let manager = app.autolaunch();
                if manager.is_enabled().unwrap_or(false) {
                    if let Err(e) = manager.enable() {
                        devlog::log_dev!("apikey: ghi lại mục khởi động cùng Windows lỗi: {e}");
                    }
                }
            }

            tray::create(app.handle(), &providers, loaded.active.as_deref())?;

            // Popup nổi: áp trạng thái ghim đã lưu rồi chạy vòng lặp hỏi số dư.
            if let Some(win) = app.get_webview_window(float::WINDOW) {
                let _ = win.set_always_on_top(float_config.pinned);
            }
            float::spawn(app.handle().clone());

            if !started_hidden {
                show_main(app.handle());
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // Nhớ vị trí popup nổi ngay khi kéo; chỉ ghi vào bộ nhớ, file ghi lúc ẩn.
            if let tauri::WindowEvent::Moved(pos) = event {
                if window.label() == float::WINDOW {
                    let state = window.state::<AppState>();
                    let mut config = state.float.lock().unwrap();
                    config.x = Some(pos.x);
                    config.y = Some(pos.y);
                }
                return;
            }
            // Nút X chỉ ẩn xuống tray; thoát hẳn bằng menu tray.
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    api.prevent_close();
                    let _ = window.hide();
                } else if window.label() == float::WINDOW {
                    // Popup nổi không đóng hẳn, chỉ ẩn như nút đóng trên popup.
                    api.prevent_close();
                    let _ = window.hide();
                    let state = window.state::<AppState>();
                    *state.float_shown_at.lock().unwrap() = None;
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            load_state,
            save_state,
            apply_provider,
            fetch_models,
            fetch_usage,
            open_settings_folder,
            autostart_enabled,
            set_autostart,
            float::get_float_config,
            float::set_float_enabled,
            float::set_float_pinned,
            float::set_float_auto_close,
            float::set_float_opacity,
            float::reset_float_position,
            float::get_float_data,
            float::hide_float
        ])
        .run(tauri::generate_context!())
        .expect("lỗi khi chạy apikey");
}
