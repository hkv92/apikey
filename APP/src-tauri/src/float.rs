//! Cửa sổ nổi hiển thị số dư và request cuối của provider đang dùng.
//!
//! Popup chỉ hiện khi số liệu thay đổi so với lần lưu trước, và tự ẩn sau một
//! khoảng không có biến động. Vòng lặp hỏi số dư đặt ở backend để vẫn chạy khi
//! cửa sổ chính ẩn xuống tray.

use crate::{store, usage, AppState, Provider};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, State, WebviewWindow};

pub const WINDOW: &str = "float";

const DEFAULT_AUTO_CLOSE_SECS: u64 = 120;
/// Mặc định cũ, để nhận biết giá trị chưa từng bị người dùng sửa.
const OLD_DEFAULT_AUTO_CLOSE_SECS: u64 = 20;
/// Phiên bản cấu hình popup; dùng để migrate đúng một lần.
const CONFIG_REV: u32 = 1;
const MIN_AUTO_CLOSE_SECS: u64 = 5;
const MAX_AUTO_CLOSE_SECS: u64 = 600;
/// Khoảng nghỉ giữa hai lần kiểm tra "đã quá thời gian tự ẩn chưa".
const TICK: Duration = Duration::from_millis(800);

fn default_true() -> bool {
    true
}

fn default_auto_close_secs() -> u64 {
    DEFAULT_AUTO_CLOSE_SECS
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FloatConfig {
    /// Công tắc "Popup tiền và token". Mặc định bật.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Ghim cửa sổ luôn nằm trên cùng. Mặc định ghim.
    #[serde(default = "default_true")]
    pub pinned: bool,
    /// Số giây không có biến động thì tự ẩn.
    #[serde(default = "default_auto_close_secs")]
    pub auto_close_secs: u64,
    /// Độ hiển thị nền của popup (%): 0 = trong suốt, 100 = đục hoàn toàn.
    /// Giao diện chỉ cho chọn theo nấc 0/25/50/75/100.
    #[serde(default)]
    pub opacity_pct: u64,
    /// Vị trí đã kéo, lưu theo toạ độ màn hình.
    #[serde(default)]
    pub x: Option<i32>,
    #[serde(default)]
    pub y: Option<i32>,
    /// Phiên bản cấu hình; thiếu = bản cũ chưa migrate.
    #[serde(default)]
    pub rev: u32,
}

impl Default for FloatConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            pinned: true,
            auto_close_secs: DEFAULT_AUTO_CLOSE_SECS,
            opacity_pct: 0,
            x: None,
            y: None,
            rev: CONFIG_REV,
        }
    }
}

impl FloatConfig {
    pub fn clamp_secs(secs: u64) -> u64 {
        secs.clamp(MIN_AUTO_CLOSE_SECS, MAX_AUTO_CLOSE_SECS)
    }

    /// Độ trong suốt tính theo %, chặn trong khoảng 0–100.
    pub fn clamp_opacity(pct: u64) -> u64 {
        pct.min(100)
    }

    /// Nâng cấu hình cũ sang mặc định mới. Chỉ đổi khi giá trị vẫn là mặc định cũ;
    /// người dùng đã chỉnh thì giữ nguyên. Trả về true nếu cần ghi lại file.
    pub fn migrate(&mut self) -> bool {
        if self.rev >= CONFIG_REV {
            return false;
        }
        if self.auto_close_secs == OLD_DEFAULT_AUTO_CLOSE_SECS {
            self.auto_close_secs = DEFAULT_AUTO_CLOSE_SECS;
        }
        self.rev = CONFIG_REV;
        true
    }
}

/// Số liệu popup đang hiển thị. Chỉ trả về khi provider đang dùng có PAT.
#[derive(Serialize)]
pub struct FloatData {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub balance: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last: Option<usage::UsageLast>,
}

fn active_provider(state: &AppState) -> Option<Provider> {
    let id = state.active.lock().unwrap().clone()?;
    state
        .providers
        .lock()
        .unwrap()
        .iter()
        .find(|p| p.id == id)
        .cloned()
}

fn has_pat(p: &Provider) -> bool {
    p.pat.trim().starts_with("pat-")
}

/// Hai request cuối giống nhau khi trùng thời điểm và số token/chi phí.
fn same_last(a: Option<&usage::UsageLast>, b: Option<&usage::UsageLast>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => {
            a.created_at == b.created_at
                && a.input_tokens == b.input_tokens
                && a.output_tokens == b.output_tokens
                && a.cost == b.cost
        }
        _ => false,
    }
}

/// Ghi danh sách provider và cấu hình popup xuống file.
pub(crate) fn persist(app: &AppHandle, state: &AppState) {
    let providers = state.providers.lock().unwrap().clone();
    let active = state.active.lock().unwrap().clone();
    let autostart = *state.autostart.lock().unwrap();
    let config = state.float.lock().unwrap().clone();
    if let Err(e) = store::save(
        &state.store_path,
        &providers,
        active.as_deref(),
        Some(autostart),
        Some(&config),
    ) {
        crate::devlog::log_dev!("apikey: lưu cấu hình popup lỗi: {e}");
    }
}

fn on_screen(app: &AppHandle, x: i32, y: i32) -> bool {
    app.available_monitors()
        .map(|list| {
            list.iter().any(|m| {
                let pos = m.position();
                let size = m.size();
                x >= pos.x
                    && x < pos.x + size.width as i32
                    && y >= pos.y
                    && y < pos.y + size.height as i32
            })
        })
        .unwrap_or(false)
}

/// Toạ độ mặc định: góc trên bên phải màn hình chính.
fn default_position(app: &AppHandle, win: &WebviewWindow) -> (i32, i32) {
    let size = win.outer_size().unwrap_or(tauri::PhysicalSize::new(232, 88));
    match app.primary_monitor() {
        Ok(Some(monitor)) => {
            let pos = monitor.position();
            let msize = monitor.size();
            (
                pos.x + msize.width as i32 - size.width as i32 - 24,
                pos.y + 40,
            )
        }
        _ => (200, 120),
    }
}

/// Tâm màn hình chính, để khôi phục vị trí popup khi bị kéo ra ngoài tầm nhìn.
fn center_position(app: &AppHandle, win: &WebviewWindow) -> (i32, i32) {
    let size = win.outer_size().unwrap_or(tauri::PhysicalSize::new(232, 88));
    match app.primary_monitor() {
        Ok(Some(monitor)) => {
            let pos = monitor.position();
            let msize = monitor.size();
            (
                pos.x + (msize.width as i32 - size.width as i32) / 2,
                pos.y + (msize.height as i32 - size.height as i32) / 2,
            )
        }
        _ => (200, 120),
    }
}

/// Đặt lại đúng vị trí đã kéo; vị trí cũ rơi ra ngoài màn hình thì về mặc định.
fn place(app: &AppHandle, state: &AppState, win: &WebviewWindow) {
    let saved = {
        let config = state.float.lock().unwrap();
        (config.x, config.y)
    };
    let (x, y) = match saved {
        (Some(x), Some(y)) if on_screen(app, x, y) => (x, y),
        _ => {
            crate::devlog::log_trace!("apikey: vị trí popup đã lưu nằm ngoài màn hình -> dùng vị trí mặc định");
            default_position(app, win)
        }
    };
    let _ = win.set_position(PhysicalPosition::new(x, y));
}

/// Gắn cờ `WS_EX_NOACTIVATE` cho cửa sổ popup: nó vẫn hiện trên cùng và nhận
/// click, nhưng không bao giờ tự đoạt focus, nên app đang dùng không bị gián đoạn.
#[cfg(windows)]
fn set_no_activate(win: &WebviewWindow) {
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, GWL_EXSTYLE, WS_EX_NOACTIVATE,
    };
    if let Ok(hwnd) = win.hwnd() {
        let hwnd = windows::Win32::Foundation::HWND(hwnd.0);
        unsafe {
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
            SetWindowLongPtrW(
                hwnd,
                GWL_EXSTYLE,
                (style | WS_EX_NOACTIVATE.0) as isize,
            );
        }
    }
}

fn show(app: &AppHandle, state: &AppState) {
    let Some(win) = app.get_webview_window(WINDOW) else {
        return;
    };
    // Mỗi lần show Windows đều kích hoạt cửa sổ; cờ NOACTIVATE chỉ áp dụng khi
    // cửa sổ được tạo lại nên phải đặt lại trước mỗi lần hiện.
    #[cfg(windows)]
    set_no_activate(&win);
    place(app, state, &win);
    // Popup đang ẩn thì giao diện chưa kịp tự giãn khổ theo số liệu mới (vòng
    // chờ vẽ không chạy khi cửa sổ ẩn). Chờ một nhịp ngắn cho nó đo và đổi khổ
    // xong trước khi hiện, tránh khung hình đầu bị cắt nội dung.
    let was_hidden = !win.is_visible().unwrap_or(true);
    if was_hidden {
        std::thread::sleep(Duration::from_millis(120));
    }
    let pinned = state.float.lock().unwrap().pinned;
    let _ = win.set_always_on_top(pinned);
    let shown = win.show();
    crate::devlog::log_trace!(
        "apikey: hiện popup (trước đó {}, kết quả show: {:?})",
        if was_hidden { "đang ẩn" } else { "đang hiện" },
        shown
    );
    crate::devlog::log_trace!(
        "apikey: popup sau khi hiện: đang hiện {}, vị trí {:?}, khổ {:?}",
        win.is_visible().unwrap_or(false),
        win.outer_position().map(|p| (p.x, p.y)).ok(),
        win.outer_size().map(|s| (s.width, s.height)).ok()
    );
    *state.float_shown_at.lock().unwrap() = Some(Instant::now());
}

pub fn hide(app: &AppHandle, state: &AppState) {
    if let Some(win) = app.get_webview_window(WINDOW) {
        let _ = win.hide();
    }
    *state.float_shown_at.lock().unwrap() = None;
    remember_position(app, state);
}

/// Kéo xong vị trí nằm trong bộ nhớ; chỉ ghi file khi vị trí thật sự đổi.
fn remember_position(app: &AppHandle, state: &AppState) {
    let Some(win) = app.get_webview_window(WINDOW) else {
        return;
    };
    let Ok(pos) = win.outer_position() else {
        return;
    };
    let changed = {
        let mut config = state.float.lock().unwrap();
        if config.x == Some(pos.x) && config.y == Some(pos.y) {
            false
        } else {
            config.x = Some(pos.x);
            config.y = Some(pos.y);
            true
        }
    };
    if changed {
        persist(app, state);
    }
}

/// Đổi provider: ẩn ngay, không hiện lại cho tới khi số liệu thật sự đổi.
pub fn reset_after_switch(app: &AppHandle, state: &AppState) {
    if let Some(win) = app.get_webview_window(WINDOW) {
        let _ = win.hide();
    }
    *state.float_shown_at.lock().unwrap() = None;
}

/// Ẩn popup khi công tắc tắt, provider không có PAT, hoặc đã quá giờ tự ẩn.
fn tick(app: &AppHandle) {
    let state = app.state::<AppState>();
    let (enabled, secs) = {
        let config = state.float.lock().unwrap();
        (config.enabled, config.auto_close_secs)
    };
    let can_show = enabled
        && active_provider(&state)
            .as_ref()
            .map(has_pat)
            .unwrap_or(false);
    let shown = *state.float_shown_at.lock().unwrap();

    if !can_show {
        if shown.is_some() {
            crate::devlog::log_trace!("apikey: ẩn popup: công tắc tắt hoặc provider không có PAT");
            hide(app, &state);
        }
        return;
    }
    if shown
        .map(|t| t.elapsed() >= Duration::from_secs(secs))
        .unwrap_or(false)
    {
        crate::devlog::log_trace!("apikey: ẩn popup: {secs}s không có biến động");
        hide(app, &state);
    }
}

/// Hỏi số dư một lần, trả về khoảng chờ tới lần hỏi sau.
fn poll(app: &AppHandle) -> Duration {
    let state = app.state::<AppState>();
    let Some(provider) = active_provider(&state) else {
        crate::devlog::log_trace!("apikey: bỏ qua kiểm tra: chưa có provider đang dùng");
        return TICK;
    };
    let interval = Duration::from_secs(provider.usage_interval_secs.clamp(1, 3600));
    if !has_pat(&provider) || provider.base_url.trim().is_empty() {
        crate::devlog::log_trace!(
            "apikey: bỏ qua kiểm tra '{}': thiếu PAT hoặc Base URL",
            provider.name
        );
        return interval;
    }

    let enabled = state.float.lock().unwrap().enabled;
    let main_visible = app
        .get_webview_window("main")
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(false);
    // Công tắc tắt và cửa sổ chính đang ẩn: không cần hỏi số dư.
    if !enabled && !main_visible {
        crate::devlog::log_trace!("apikey: bỏ qua kiểm tra: popup tắt và cửa sổ chính đang ẩn");
        return interval;
    }
    crate::devlog::log_trace!(
        "apikey: kiểm tra '{}' (chu kỳ {}s, popup {}, cửa sổ chính {})",
        provider.name,
        interval.as_secs(),
        if enabled { "bật" } else { "tắt" },
        if main_visible { "hiện" } else { "ẩn" }
    );

    let pat = provider.pat.trim().to_string();
    let api_key = provider.key.trim().to_string();
    let seen = provider.usage_last.as_ref().map(|l| l.created_at.as_str());
    match tauri::async_runtime::block_on(usage::fetch_usage(
        &provider.base_url,
        &pat,
        &api_key,
        seen,
    )) {
        Ok(summary) => apply_usage(app, &state, &provider, summary, enabled),
        Err(e) => crate::devlog::log_dev!("apikey: đọc số dư lỗi: {e}"),
    }
    interval
}

fn apply_usage(
    app: &AppHandle,
    state: &AppState,
    provider: &Provider,
    summary: usage::UsageSummary,
    enabled: bool,
) {
    // Lỗi đọc số dư trả `None`: giữ số cũ thay vì coi là biến động.
    let balance = summary.balance.or(provider.usage_balance);
    let last = summary.last.or_else(|| provider.usage_last.clone());
    // Lần lấy đầu tiên chỉ dùng để đặt mốc, không bật popup.
    let had_baseline = provider.usage_balance.is_some() || provider.usage_last.is_some();
    let changed =
        balance != provider.usage_balance || !same_last(provider.usage_last.as_ref(), last.as_ref());
    crate::devlog::log_trace!(
        "apikey: kết quả: số dư {:?} -> {:?}; request cuối {} -> {}; có mốc cũ: {}; {}",
        provider.usage_balance,
        balance,
        provider
            .usage_last
            .as_ref()
            .map_or("không có".to_string(), |l| l.created_at.clone()),
        last.as_ref()
            .map_or("không có".to_string(), |l| l.created_at.clone()),
        had_baseline,
        if changed { "CÓ ĐỔI" } else { "không đổi" }
    );
    if !changed {
        return;
    }

    let pat = provider.pat.trim().to_string();
    {
        let mut list = state.providers.lock().unwrap();
        // Số dư là của cả tài khoản: mọi provider dùng chung PAT nhận cùng giá trị.
        if let Some(b) = summary.balance {
            for p in list.iter_mut() {
                if !p.pat.trim().is_empty() && p.pat.trim() == pat {
                    p.usage_balance = Some(b);
                }
            }
        }
        // Request cuối gắn với đúng key đang bật: chỉ provider này được cập nhật.
        if let Some(p) = list.iter_mut().find(|p| p.id == provider.id) {
            p.usage_last = last;
        }
    }

    persist(app, state);
    let list = state.providers.lock().unwrap().clone();
    let _ = app.emit("usage-changed", list);

    if enabled && had_baseline {
        crate::devlog::log_trace!("apikey: có biến động -> bật popup");
        show(app, state);
    } else {
        crate::devlog::log_trace!(
            "apikey: có biến động nhưng không bật popup (popup bật: {enabled}, có mốc cũ: {had_baseline})"
        );
    }
}

/// Chạy một luồng nền: kiểm tra tự ẩn mỗi 0,8 giây và hỏi số dư theo chu kỳ.
pub fn spawn(app: AppHandle) {
    std::thread::spawn(move || {
        let mut next_poll = Instant::now();
        loop {
            std::thread::sleep(TICK);
            tick(&app);
            if Instant::now() >= next_poll {
                let interval = poll(&app);
                next_poll = Instant::now() + interval;
            }
        }
    });
}

#[tauri::command]
pub fn get_float_config(state: State<'_, AppState>) -> FloatConfig {
    state.float.lock().unwrap().clone()
}

#[tauri::command]
pub fn set_float_enabled(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<(), String> {
    state.float.lock().unwrap().enabled = enabled;
    if !enabled {
        hide(&app, &state);
    }
    persist(&app, &state);
    Ok(())
}

#[tauri::command]
pub fn set_float_pinned(
    app: AppHandle,
    state: State<'_, AppState>,
    pinned: bool,
) -> Result<(), String> {
    state.float.lock().unwrap().pinned = pinned;
    if let Some(win) = app.get_webview_window(WINDOW) {
        let _ = win.set_always_on_top(pinned);
    }
    persist(&app, &state);
    Ok(())
}

#[tauri::command]
pub fn set_float_auto_close(
    app: AppHandle,
    state: State<'_, AppState>,
    secs: u64,
) -> Result<(), String> {
    state.float.lock().unwrap().auto_close_secs = FloatConfig::clamp_secs(secs);
    persist(&app, &state);
    Ok(())
}

/// Đổi độ trong suốt của popup; giao diện popup nghe sự kiện để áp ngay.
#[tauri::command]
pub fn set_float_opacity(
    app: AppHandle,
    state: State<'_, AppState>,
    pct: u64,
) -> Result<(), String> {
    state.float.lock().unwrap().opacity_pct = FloatConfig::clamp_opacity(pct);
    persist(&app, &state);
    let _ = app.emit("float-config-changed", ());
    Ok(())
}

#[tauri::command]
pub fn get_float_data(state: State<'_, AppState>) -> Option<FloatData> {
    let provider = active_provider(&state)?;
    if !has_pat(&provider) {
        return None;
    }
    Some(FloatData {
        name: provider.name.trim().to_string(),
        balance: provider.usage_balance,
        last: provider.usage_last,
    })
}

#[tauri::command]
pub fn hide_float(app: AppHandle, state: State<'_, AppState>) {
    hide(&app, &state);
}

/// Reset popup: đưa popup về giữa màn hình chính và về luôn trạng thái ghim
/// (luôn nằm trên cùng), rồi lưu lại. Nếu popup đang hiện thì áp ngay; vị trí
/// cũ bị kéo ra ngoài tầm nhìn cũng thoát được nhờ dời về giữa màn hình.
#[tauri::command]
pub fn reset_float(app: AppHandle, state: State<'_, AppState>) {
    if let Some(win) = app.get_webview_window(WINDOW) {
        let (cx, cy) = center_position(&app, &win);
        let _ = win.set_always_on_top(true);
        let _ = win.set_position(PhysicalPosition::new(cx, cy));
        {
            let mut config = state.float.lock().unwrap();
            config.pinned = true;
            config.x = Some(cx);
            config.y = Some(cy);
        }
    } else {
        // Không thấy cửa sổ popup: vẫn về ghim và xoá vị trí đã lưu, lần
        // hiện sau tự về mặc định ở góc trên bên phải.
        let mut config = state.float.lock().unwrap();
        config.pinned = true;
        config.x = None;
        config.y = None;
    }
    persist(&app, &state);
    let _ = app.emit("float-config-changed", ());
}
