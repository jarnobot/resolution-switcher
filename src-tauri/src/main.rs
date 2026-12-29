#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod preview;

use tauri::{Manager, RunEvent};

fn main() {
    tauri::Builder::default()
        .manage(preview::Preview::default())
        .invoke_handler(tauri::generate_handler![
            commands::load_config,
            commands::default_config,
            commands::save_config,
            commands::get_display_info,
            commands::minimize_window,
            commands::close_window,
            preview::start_preview,
            preview::revert_preview,
            preview::keep_preview,
        ])
        .setup(|app| {
            let window = app.get_webview_window("main").unwrap();
            // Set icon explicitly at runtime so Windows uses the full multi-res ICO
            // for the taskbar button and Alt+Tab thumbnail
            let icon_bytes = include_bytes!("../icons/icon.ico");
            if let Ok(icon) = tauri::image::Image::from_bytes(icon_bytes) {
                let _ = window.set_icon(icon);
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            // `code` is only set by our own `exit` below, which must go through.
            if let RunEvent::ExitRequested { code: None, api, .. } = event {
                api.prevent_exit();
                let app = app.clone();
                std::thread::spawn(move || {
                    if let Err(e) = app.state::<preview::Preview>().close() {
                        eprintln!("could not revert preview on exit: {e}");
                    }
                    app.exit(0);
                });
            }
        });
}
