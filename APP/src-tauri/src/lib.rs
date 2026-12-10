mod crypto;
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

    store::save(&state.store_path, providers, active.as_deref(), autostart)?;
    *state.providers.lock().unwrap() = providers.to_vec();
    *state.active.lock().unwrap() = active.clone();

    if let Err(e) = tray::rebuild(app, providers, active.as_deref()) {
        eprintln!("apikey: cập nhật tray lỗi: {e}");
    }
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
    providers: Vec<Provider>,
) -> Result<(), String> {
    let mut active = state.active.lock().unwrap().clone();
    // Provider đang dùng bị xoá thì bỏ luôn trạng thái active.
    if let Some(id) = &active {
        if !providers.iter().any(|p| &p.id == id) {
            active = None;
        }
    }
    store::save(
        &state.store_path,
        &providers,
        active.as_deref(),
        Some(*state.autostart.lock().unwrap()),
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
    store::save(&state.store_path, &providers, active.as_deref(), Some(enabled))?;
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

/// Số dư và request cuối qua API quản lý của provider (hiện hỗ trợ Vilao).
/// PAT gắn với tài khoản nên provider dùng chung PAT sẽ nhận cùng kết quả.
#[tauri::command]
async fn fetch_usage(base_url: String, pat: String) -> Result<usage::UsageSummary, String> {
    usage::fetch_usage(&base_url, &pat).await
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
            let providers: Vec<Provider> =
                loaded.providers.into_iter().map(clean_models).collect();
            // Chưa từng chọn lần nào thì mặc định bật khởi động cùng Windows và ghi lại lựa chọn.
            let autostart = loaded.autostart.unwrap_or(true);
            app.manage(AppState {
                providers: Mutex::new(providers.clone()),
                active: Mutex::new(loaded.active.clone()),
                autostart: Mutex::new(autostart),
                settings_path,
                store_path,
            });

            if loaded.autostart.is_none() {
                if let Err(e) = set_autostart(app.handle().clone(), app.state(), autostart) {
                    eprintln!("apikey: bật khởi động cùng Windows lỗi: {e}");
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
                        eprintln!("apikey: ghi lại mục khởi động cùng Windows lỗi: {e}");
                    }
                }
            }

            tray::create(app.handle(), &providers, loaded.active.as_deref())?;

            if !started_hidden {
                show_main(app.handle());
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // Nút X chỉ ẩn xuống tray; thoát hẳn bằng menu tray.
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    api.prevent_close();
                    let _ = window.hide();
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
            set_autostart
        ])
        .run(tauri::generate_context!())
        .expect("lỗi khi chạy apikey");
}
