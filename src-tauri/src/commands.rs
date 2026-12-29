use resolution_core::{get_current_mode, supported_modes, Config, DisplayMode};
use serde::Serialize;
use tauri::WebviewWindow;

#[derive(Serialize)]
pub struct DisplayInfo {
    current: DisplayMode,
    modes: Vec<DisplayMode>,
}

/// The saved config, or null on first run.
#[tauri::command]
pub fn load_config() -> Result<Option<Config>, String> {
    Config::load().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn default_config() -> Config {
    Config::default()
}

#[tauri::command]
pub fn save_config(config: Config) -> Result<(), String> {
    config.save().map_err(|e| e.to_string())
}

/// What the primary display is doing now and what it could do.
#[tauri::command(async)]
pub fn get_display_info() -> Result<DisplayInfo, String> {
    let current = get_current_mode().map_err(|e| e.to_string())?;
    Ok(DisplayInfo { current, modes: supported_modes() })
}

#[tauri::command]
pub fn minimize_window(window: WebviewWindow) -> Result<(), String> {
    window.minimize().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn close_window(window: WebviewWindow) -> Result<(), String> {
    window.close().map_err(|e| e.to_string())
}
