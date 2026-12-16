//! Tray icon: chuột trái mở cửa sổ, chuột phải ra menu danh sách provider + Thoát.

use crate::{Provider, AppState};
use tauri::menu::{CheckMenuItem, IsMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Wry};

pub const TRAY_ID: &str = "apikey-tray";

fn display_name(p: &Provider) -> String {
    let name = p.name.trim();
    if !name.is_empty() {
        return name.to_string();
    }
    let base = p.base_url.trim().trim_end_matches('/');
    if !base.is_empty() {
        return base
            .trim_start_matches("https://")
            .trim_start_matches("http://")
            .to_string();
    }
    "Provider chưa đặt tên".to_string()
}

fn tooltip(providers: &[Provider], active: Option<&str>) -> String {
    match active.and_then(|id| providers.iter().find(|p| p.id == id)) {
        Some(p) => format!("apikey — {}", display_name(p)),
        None => "apikey — chưa chọn provider".to_string(),
    }
}

fn build_menu(
    app: &AppHandle,
    providers: &[Provider],
    active: Option<&str>,
) -> tauri::Result<Menu<Wry>> {
    // Dùng checkbox của menu hệ thống để dấu ✓ nằm ở rãnh riêng bên trái, tên provider
    // luôn thẳng hàng với nhau. Tự ghép "✓" vào chuỗi thì glyph rộng hơn dấu cách và
    // các dòng không có ✓ bị đẩy lệch sang phải.
    let mut items: Vec<CheckMenuItem<Wry>> = Vec::new();
    let mut empty: Vec<MenuItem<Wry>> = Vec::new();

    if providers.is_empty() {
        empty.push(MenuItem::with_id(
            app,
            "none",
            "Chưa có provider nào",
            false,
            None::<&str>,
        )?);
    } else {
        for p in providers {
            items.push(CheckMenuItem::with_id(
                app,
                format!("prov:{}", p.id),
                display_name(p),
                true,
                Some(p.id.as_str()) == active,
                None::<&str>,
            )?);
        }
    }

    let separator = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Thoát", true, None::<&str>)?;

    let mut refs: Vec<&dyn IsMenuItem<Wry>> =
        items.iter().map(|i| i as &dyn IsMenuItem<Wry>).collect();
    refs.extend(empty.iter().map(|i| i as &dyn IsMenuItem<Wry>));
    refs.push(&separator);
    refs.push(&quit);
    Menu::with_items(app, &refs)
}

fn on_menu_event(app: &AppHandle, event: MenuEvent) {
    let id = event.id().as_ref().to_string();
    match id.as_str() {
        "quit" => app.exit(0),
        other => {
            let Some(provider_id) = other.strip_prefix("prov:") else {
                return;
            };
            let state = app.state::<AppState>();
            let providers = state.providers.lock().unwrap().clone();
            if let Err(err) = crate::apply_inner(app, state.inner(), &providers, provider_id) {
                // Chuyển từ tray mà thiếu dữ liệu thì mở cửa sổ để người dùng thấy lý do.
                crate::devlog::log_dev!("apikey: chuyển provider lỗi: {err}");
                crate::show_main(app);
                let _ = app.emit("apply-error", err);
            }
        }
    }
}

pub fn create(
    app: &AppHandle,
    providers: &[Provider],
    active: Option<&str>,
) -> tauri::Result<()> {
    let menu = build_menu(app, providers, active)?;

    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip(tooltip(providers, active))
        .on_menu_event(on_menu_event)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                crate::show_main(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder.build(app)?;
    Ok(())
}

pub fn rebuild(
    app: &AppHandle,
    providers: &[Provider],
    active: Option<&str>,
) -> tauri::Result<()> {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return Ok(());
    };
    let menu = build_menu(app, providers, active)?;
    tray.set_menu(Some(menu))?;
    let tip = tooltip(providers, active);
    let _ = tray.set_tooltip(Some(tip.as_str()));
    Ok(())
}
