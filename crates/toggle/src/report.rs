use resolution_core::config::data_dir;
use std::io::Write;

/// Tells the user why nothing happened. A silent failure looks like a dead button.
pub fn failure(msg: &str) {
    log(msg);
    show_message(msg);
}

/// Appends to `toggle.log`. Best effort: there is nowhere left to report to.
pub fn log(msg: &str) {
    let _ = try_log(msg);
}

fn try_log(msg: &str) -> Result<(), Box<dyn std::error::Error>> {
    let dir = data_dir()?;
    std::fs::create_dir_all(&dir)?;
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("toggle.log"))?;
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs();
    writeln!(file, "[{timestamp}] {msg}")?;
    Ok(())
}

#[cfg(windows)]
fn show_message(msg: &str) {
    use windows::core::{w, HSTRING};
    use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONWARNING, MB_SETFOREGROUND};

    // SAFETY: both strings are null-terminated and outlive the call.
    unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(msg),
            w!("Resolution Switcher"),
            MB_ICONWARNING | MB_SETFOREGROUND,
        );
    }
}

#[cfg(not(windows))]
fn show_message(msg: &str) {
    eprintln!("{msg}");
}
