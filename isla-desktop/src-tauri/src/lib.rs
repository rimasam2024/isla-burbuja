#[cfg(windows)]
mod platform;

use isla_core::{Envelope, IslandEvent, encode_envelope};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{Manager, WebviewWindow};

#[tauri::command]
fn demo_event() -> Result<String, String> {
    let envelope = Envelope::new(
        "isla-desktop",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|error| error.to_string())?
            .as_millis() as u64,
        IslandEvent::Media {
            app: "Isla Burbuja".into(),
            title: "Midnight City".into(),
            artist: Some("M83".into()),
            playing: true,
            position_ms: 42_000,
            duration_ms: 244_000,
        },
    );
    encode_envelope(envelope).map_err(|error| error.to_string())
}

fn place_window(window: &WebviewWindow) -> tauri::Result<()> {
    let Some(monitor) = window.primary_monitor()? else {
        return Ok(());
    };
    let work = monitor.work_area();
    let scale = monitor.scale_factor();
    let width = 420.0 * scale;
    let x = work.position.x as f64 + (work.size.width as f64 - width) / 2.0;
    window.set_position(tauri::PhysicalPosition::new(
        x.round() as i32,
        work.position.y,
    ))?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![demo_event])
        .setup(|app| {
            let window = app.get_webview_window("island").expect("island window");
            place_window(&window)?;
            window.set_ignore_cursor_events(true)?;
            #[cfg(windows)]
            platform::windows::hover::start(app.handle().clone(), window.clone());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
