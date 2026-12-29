pub mod config;
pub mod display;
pub mod modes;

pub use config::{Config, ConfigError, Profile, Resolution};
pub use display::{
    check_resolution, get_current_mode, restore_saved_mode, set_resolution, supported_modes,
    DisplayError, Persistence,
};
pub use modes::{nearest_hz, plan_switch, DisplayMode, Plan, Slot};
