#![windows_subsystem = "windows"]

mod cli;
mod jumplist;
mod report;

use cli::Command;
use resolution_core::{
    get_current_mode, plan_switch, set_resolution, supported_modes, Config, Persistence, Slot,
};
use std::error::Error;
use std::path::PathBuf;

const SETTINGS_EXE: &str = "resolution-switcher-app.exe";

fn main() {
    let settings_exe = find_settings_exe();
    if let Err(e) = run(settings_exe.as_deref()) {
        report::failure(&e.to_string());
    }
    if let Err(e) = jumplist::setup(settings_exe.as_deref()) {
        report::log(&format!("jump list: {e}"));
    }
}

fn run(settings_exe: Option<&std::path::Path>) -> Result<(), Box<dyn Error>> {
    let requested = match cli::parse(std::env::args().skip(1))? {
        Command::Toggle => None,
        Command::Native => Some(Slot::Native),
        Command::Custom => Some(Slot::Custom),
    };

    // Never switch to made-up defaults: without a saved config, open settings.
    let Some(config) = Config::load()? else {
        let exe = settings_exe
            .ok_or("No profiles saved yet. Open Resolution Switcher and save one first.")?;
        std::process::Command::new(exe).spawn()?;
        return Ok(());
    };

    let current = get_current_mode()?.resolution();
    let plan = plan_switch(&config, &current, &supported_modes(), requested);
    let profile = &config.profiles[plan.profile_idx];
    set_resolution(profile.resolution(plan.slot), profile.hz, Persistence::Permanent)
        .map_err(|e| format!("{}: {e}", profile.name))?;

    if plan.profile_idx != config.active_idx {
        Config { active_idx: plan.profile_idx, ..config }.save()?;
    }
    Ok(())
}

fn find_settings_exe() -> Option<PathBuf> {
    // Side by side covers the installer and a local build; the rest covers a
    // toggle that was copied elsewhere (NSIS per-user, then MSI machine-wide).
    let beside_toggle = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.to_owned()));
    let install_root = |var: &str| {
        std::env::var_os(var).map(|root| PathBuf::from(root).join("Resolution Switcher"))
    };
    [beside_toggle, install_root("LOCALAPPDATA"), install_root("PROGRAMFILES")]
        .into_iter()
        .flatten()
        .map(|dir| dir.join(SETTINGS_EXE))
        .find(|exe| exe.exists())
}
