#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod youtube;

#[tauri::command]
fn set_always_on_top(window: tauri::Window, enabled: bool) -> Result<(), String> {
    window.set_always_on_top(enabled).map_err(|e| e.to_string())
}

#[tauri::command]
async fn video_info(
    client: tauri::State<'_, reqwest::Client>,
    id: String,
) -> Result<youtube::Track, String> {
    youtube::video_info(&client, &id).await
}

fn main() {
    tauri::Builder::default()
        .manage(youtube::client())
        .invoke_handler(tauri::generate_handler![set_always_on_top, video_info])
        .run(tauri::generate_context!())
        .expect("error while running Music Player");
}
