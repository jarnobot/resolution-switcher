use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Resolution {
    pub w: u32,
    pub h: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Profile {
    pub name: String,
    pub native: Resolution,
    pub custom: Resolution,
    pub hz: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    pub active_idx: usize,
    pub profiles: [Profile; 2],
}

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Could not find config directory")]
    NoConfigDir,
    #[error("Profile \"{profile}\": {problem}")]
    Invalid { profile: String, problem: &'static str },
}

const MAX_DIMENSION: u32 = 16384;
const MAX_HZ: u32 = 2000;

/// Folder holding `profiles.json` and `toggle.log`.
pub fn data_dir() -> Result<PathBuf, ConfigError> {
    dirs::config_dir()
        .map(|dir| dir.join("ResolutionSwitcher"))
        .ok_or(ConfigError::NoConfigDir)
}

fn config_path() -> Result<PathBuf, ConfigError> {
    Ok(data_dir()?.join("profiles.json"))
}

impl Profile {
    fn validate(&self) -> Result<(), ConfigError> {
        let size_ok = |r: &Resolution| {
            (1..=MAX_DIMENSION).contains(&r.w) && (1..=MAX_DIMENSION).contains(&r.h)
        };
        let problem = if self.name.trim().is_empty() {
            "name is empty"
        } else if !size_ok(&self.native) {
            "native resolution is out of range"
        } else if !size_ok(&self.custom) {
            "custom resolution is out of range"
        } else if !(1..=MAX_HZ).contains(&self.hz) {
            "refresh rate is out of range"
        } else {
            return Ok(());
        };
        Err(ConfigError::Invalid { profile: self.name.clone(), problem })
    }
}

impl Config {
    /// The saved config, or `None` if nothing has been saved yet.
    /// A damaged file is an error, never silently replaced by defaults.
    pub fn load() -> Result<Option<Self>, ConfigError> {
        Self::load_from(&config_path()?)
    }

    pub fn save(&self) -> Result<(), ConfigError> {
        self.save_to(&config_path()?)
    }

    fn load_from(path: &Path) -> Result<Option<Self>, ConfigError> {
        let raw = match std::fs::read_to_string(path) {
            Ok(raw) => raw,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        // Editors such as Notepad may prepend a BOM, which serde_json rejects.
        let config: Self = serde_json::from_str(raw.trim_start_matches('\u{feff}'))?;
        config.validate()?;
        let active_idx = config.active_idx.min(config.profiles.len() - 1);
        Ok(Some(Self { active_idx, ..config }))
    }

    fn save_to(&self, path: &Path) -> Result<(), ConfigError> {
        self.validate()?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        // Set a damaged file aside instead of overwriting what might be repairable.
        if let Err(ConfigError::Json(_) | ConfigError::Invalid { .. }) = Self::load_from(path) {
            std::fs::rename(path, path.with_extension("damaged.json"))?;
        }
        // Write then rename, so a crash cannot leave a half-written config.
        let temp = path.with_extension("json.tmp");
        let mut file = std::fs::File::create(&temp)?;
        file.write_all(serde_json::to_string_pretty(self)?.as_bytes())?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&temp, path)?;
        Ok(())
    }

    fn validate(&self) -> Result<(), ConfigError> {
        self.profiles.iter().try_for_each(Profile::validate)
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            active_idx: 0,
            profiles: [
                Profile {
                    name: "Monitor A".into(),
                    native: Resolution { w: 2560, h: 1440 },
                    custom: Resolution { w: 1920, h: 1080 },
                    hz: 240,
                },
                Profile {
                    name: "Monitor B".into(),
                    native: Resolution { w: 3840, h: 2160 },
                    custom: Resolution { w: 1920, h: 1080 },
                    hz: 144,
                },
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A unique folder that is removed when the test ends.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir()
                .join(format!("resolution-core-{}-{name}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn file(&self) -> PathBuf {
            self.0.join("profiles.json")
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn with_first_profile(change: impl Fn(Profile) -> Profile) -> Config {
        let Config { active_idx, profiles: [a, b] } = Config::default();
        Config { active_idx, profiles: [change(a), b] }
    }

    #[test]
    fn missing_file_is_none() {
        let dir = TempDir::new("missing");
        assert!(Config::load_from(&dir.file()).unwrap().is_none());
    }

    #[test]
    fn save_and_load_round_trip() {
        let dir = TempDir::new("roundtrip");
        let config = with_first_profile(|p| Profile { name: "Työ".into(), hz: 610, ..p });
        config.save_to(&dir.file()).unwrap();
        assert_eq!(Config::load_from(&dir.file()).unwrap(), Some(config));
        assert!(!dir.0.join("profiles.json.tmp").exists());
    }

    #[test]
    fn reads_files_written_by_version_0_1() {
        let dir = TempDir::new("v01");
        let raw = r#"{"activeIdx":1,"profiles":[
            {"name":"A","native":{"w":1920,"h":1080},"custom":{"w":1380,"h":1080},"hz":610},
            {"name":"B","native":{"w":2560,"h":1440},"custom":{"w":1840,"h":1440},"hz":360}]}"#;
        std::fs::write(dir.file(), format!("\u{feff}{raw}")).unwrap();
        let config = Config::load_from(&dir.file()).unwrap().unwrap();
        assert_eq!(config.active_idx, 1);
        assert_eq!(config.profiles[0].custom, Resolution { w: 1380, h: 1080 });
    }

    #[test]
    fn damaged_file_is_an_error() {
        let dir = TempDir::new("damaged");
        for raw in ["", "{", r#"{"activeIdx":0,"profiles":[]}"#] {
            std::fs::write(dir.file(), raw).unwrap();
            assert!(Config::load_from(&dir.file()).is_err(), "accepted {raw:?}");
        }
    }

    #[test]
    fn saving_over_a_damaged_file_keeps_a_copy() {
        let dir = TempDir::new("backup");
        std::fs::write(dir.file(), "{ my profiles").unwrap();
        Config::default().save_to(&dir.file()).unwrap();
        let copy = std::fs::read_to_string(dir.0.join("profiles.damaged.json")).unwrap();
        assert_eq!(copy, "{ my profiles");
        assert_eq!(Config::load_from(&dir.file()).unwrap(), Some(Config::default()));
    }

    #[test]
    fn out_of_range_active_index_is_clamped() {
        let dir = TempDir::new("index");
        Config { active_idx: 5, ..Config::default() }.save_to(&dir.file()).unwrap();
        assert_eq!(Config::load_from(&dir.file()).unwrap().unwrap().active_idx, 1);
    }

    #[test]
    fn invalid_profiles_are_not_saved() {
        let dir = TempDir::new("invalid");
        let invalid = [
            with_first_profile(|p| Profile { name: "  ".into(), ..p }),
            with_first_profile(|p| Profile { native: Resolution { w: 0, h: 1080 }, ..p }),
            with_first_profile(|p| Profile { custom: Resolution { w: 1920, h: 99999 }, ..p }),
            with_first_profile(|p| Profile { hz: 0, ..p }),
        ];
        for config in invalid {
            assert!(config.save_to(&dir.file()).is_err(), "saved {config:?}");
        }
        assert!(!dir.file().exists());
    }
}
