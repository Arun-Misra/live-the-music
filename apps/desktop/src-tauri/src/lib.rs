use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct DesktopStatus {
    product_name: &'static str,
    app_version: &'static str,
    integration_stage: &'static str,
    audio_engine: &'static str,
    playback_available: bool,
}

#[tauri::command]
fn get_desktop_status() -> DesktopStatus {
    // The standalone audio POC is not yet wired into this shell.
    // Keep the UI honest rather than reporting mock state as real playback.
    DesktopStatus {
        product_name: "LiveTheMusic",
        app_version: env!("CARGO_PKG_VERSION"),
        integration_stage: "ui_scaffold",
        audio_engine: "standalone_poc",
        playback_available: false,
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![get_desktop_status])
        .run(tauri::generate_context!())
        .expect("error while running LiveTheMusic desktop shell");
}
