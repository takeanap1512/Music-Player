#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod background;
mod memory;
mod settings;
mod soundcloud;
mod youtube;

use serde::Serialize;
use settings::{PlayerState, Settings};
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{LogicalSize, Manager, State};

struct Store {
    path: PathBuf,
    settings: Mutex<Settings>,
}

impl Store {
    fn update(&self, change: impl FnOnce(&mut Settings)) -> Result<(), String> {
        let mut settings = self.settings.lock().map_err(|e| e.to_string())?;
        change(&mut settings);
        settings::save(&self.path, &settings).map_err(|e| format!("Không lưu được cài đặt: {e}"))
    }

    fn read<T>(&self, get: impl FnOnce(&Settings) -> T) -> Result<T, String> {
        let settings = self.settings.lock().map_err(|e| e.to_string())?;
        Ok(get(&settings))
    }
}

/// What the page is allowed to see. The API key stays on the Rust side.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    player: PlayerState,
    has_api_key: bool,
}

#[tauri::command]
fn load_state(store: State<'_, Store>) -> Result<Snapshot, String> {
    store.read(|s| Snapshot {
        player: s.player.clone(),
        has_api_key: !s.api_key.is_empty(),
    })
}

#[tauri::command]
fn save_state(store: State<'_, Store>, mut player: PlayerState) -> Result<(), String> {
    player.sanitize();
    store.update(|s| s.player = player)
}

#[tauri::command]
fn set_api_key(store: State<'_, Store>, key: String) -> Result<(), String> {
    store.update(|s| s.api_key = key.trim().to_string())
}

#[tauri::command]
fn set_always_on_top(window: tauri::Window, enabled: bool) -> Result<(), String> {
    window.set_always_on_top(enabled).map_err(|e| e.to_string())
}

/// Compact mode shows only the player, so the window shrinks with it.
fn fit_window(window: &tauri::WebviewWindow, compact: bool) -> tauri::Result<()> {
    let (min, size) = if compact {
        ((520.0, 200.0), (520.0, 200.0))
    } else {
        ((760.0, 480.0), (900.0, 580.0))
    };
    window.set_min_size(Some(LogicalSize::new(min.0, min.1)))?;
    window.set_size(LogicalSize::new(size.0, size.1))
}

#[tauri::command]
fn set_compact(window: tauri::WebviewWindow, compact: bool) -> Result<(), String> {
    fit_window(&window, compact).map_err(|e| e.to_string())
}

/// Lets the title bar take on the colour of the page below it. Needs Windows 11.
#[tauri::command]
fn set_title_bar(window: tauri::WebviewWindow, red: u8, green: u8, blue: u8) -> Result<(), String> {
    #[cfg(windows)]
    {
        #[link(name = "dwmapi")]
        extern "system" {
            fn DwmSetWindowAttribute(
                window: *mut std::ffi::c_void,
                attribute: u32,
                value: *const u32,
                size: u32,
            ) -> i32;
        }
        const CAPTION_COLOR: u32 = 35;
        let handle = window.hwnd().map_err(|e| e.to_string())?.0;
        let colour = u32::from_le_bytes([red, green, blue, 0]);
        if unsafe { DwmSetWindowAttribute(handle, CAPTION_COLOR, &colour, 4) } < 0 {
            return Err("Windows không cho đổi màu thanh tiêu đề".into());
        }
    }
    #[cfg(not(windows))]
    let _ = (window, red, green, blue);
    Ok(())
}

#[tauri::command]
async fn video_info(
    client: State<'_, reqwest::Client>,
    id: String,
) -> Result<youtube::Track, String> {
    youtube::video_info(&client, &id).await
}

#[tauri::command]
async fn search(
    client: State<'_, reqwest::Client>,
    store: State<'_, Store>,
    query: String,
) -> Result<Vec<youtube::Track>, String> {
    let key = store.read(|s| s.api_key.clone())?;
    youtube::search(&client, &key, query.trim()).await
}

#[tauri::command]
async fn soundcloud_info(
    client: State<'_, reqwest::Client>,
    url: String,
) -> Result<youtube::Track, String> {
    soundcloud::track_info(&client, &url).await
}

#[tauri::command]
async fn soundcloud_resolve(
    client: State<'_, reqwest::Client>,
    url: String,
) -> Result<String, String> {
    soundcloud::resolve_short(&client, &url).await
}

fn main() {
    tauri::Builder::default()
        .manage(youtube::client())
        .setup(|app| {
            let path = app.path().app_data_dir()?.join("settings.json");
            let settings = settings::load(&path);
            if let Some(window) = app.get_webview_window("main") {
                window.set_always_on_top(settings.player.always_on_top)?;
                if settings.player.compact {
                    fit_window(&window, true)?;
                }
                background::watch(&window);
                memory::keep_small();
            }
            app.manage(Store {
                path,
                settings: Mutex::new(settings),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            load_state,
            save_state,
            set_api_key,
            set_always_on_top,
            set_compact,
            set_title_bar,
            video_info,
            search,
            soundcloud_info,
            soundcloud_resolve
        ])
        .run(tauri::generate_context!())
        .expect("error while running Music Player");
}
