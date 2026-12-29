use crate::config::Resolution;
use crate::modes::DisplayMode;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DisplayError {
    #[error("Failed to read current display settings")]
    EnumFailed,
    #[error("{w}×{h} is not available on this display. Add it as a custom resolution in your graphics driver, or pick a listed one.")]
    Unsupported { w: u32, h: u32 },
    #[error("Resolution change failed with code {0}")]
    ChangeFailed(i32),
}

/// How long a resolution change should last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Persistence {
    /// Stored in the registry; survives a reboot.
    Permanent,
    /// Not stored; `restore_saved_mode` or a reboot undoes it.
    Temporary,
}

#[cfg(windows)]
mod win {
    use super::*;
    use crate::modes::nearest_hz;
    use std::mem;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Gdi::{
        ChangeDisplaySettingsExW, EnumDisplaySettingsExW, CDS_TEST, CDS_TYPE, CDS_UPDATEREGISTRY,
        DEVMODEW, DEVMODE_FIELD_FLAGS, DISP_CHANGE, DISP_CHANGE_BADMODE, DISP_CHANGE_SUCCESSFUL,
        DM_DISPLAYFREQUENCY, DM_PELSHEIGHT, DM_PELSWIDTH, ENUM_CURRENT_SETTINGS,
        ENUM_DISPLAY_SETTINGS_FLAGS, ENUM_DISPLAY_SETTINGS_MODE,
    };

    fn empty_devmode() -> DEVMODEW {
        // SAFETY: DEVMODEW is a plain C struct for which all-zeroes is valid.
        let zeroed: DEVMODEW = unsafe { mem::zeroed() };
        DEVMODEW { dmSize: mem::size_of::<DEVMODEW>() as u16, ..zeroed }
    }

    fn read_mode(index: ENUM_DISPLAY_SETTINGS_MODE) -> Option<DisplayMode> {
        let mut dm = empty_devmode();
        // SAFETY: `dm` is a valid DEVMODEW with dmSize set.
        let ok = unsafe {
            EnumDisplaySettingsExW(None, index, &mut dm, ENUM_DISPLAY_SETTINGS_FLAGS(0))
        };
        ok.as_bool().then_some(DisplayMode {
            w: dm.dmPelsWidth,
            h: dm.dmPelsHeight,
            hz: dm.dmDisplayFrequency,
        })
    }

    pub fn get_current_mode() -> Result<DisplayMode, DisplayError> {
        read_mode(ENUM_CURRENT_SETTINGS).ok_or(DisplayError::EnumFailed)
    }

    /// Every mode the primary display offers, largest first, without duplicates.
    pub fn supported_modes() -> Vec<DisplayMode> {
        let mut modes: Vec<DisplayMode> = (0u32..)
            .map_while(|i| read_mode(ENUM_DISPLAY_SETTINGS_MODE(i)))
            .collect();
        modes.sort_unstable_by(|a, b| b.cmp(a));
        modes.dedup();
        modes
    }

    fn change(res: &Resolution, hz: Option<u32>, flags: CDS_TYPE) -> DISP_CHANGE {
        let size: DEVMODE_FIELD_FLAGS = DM_PELSWIDTH | DM_PELSHEIGHT;
        let dm = DEVMODEW {
            dmFields: if hz.is_some() { size | DM_DISPLAYFREQUENCY } else { size },
            dmPelsWidth: res.w,
            dmPelsHeight: res.h,
            dmDisplayFrequency: hz.unwrap_or(0),
            ..empty_devmode()
        };
        // SAFETY: `dm` outlives the call and has dmSize and dmFields set.
        unsafe { ChangeDisplaySettingsExW(None, Some(&dm), HWND::default(), flags, None) }
    }

    fn apply(res: &Resolution, hz: u32, flags: CDS_TYPE) -> Result<(), DisplayError> {
        let listed_hz = nearest_hz(&supported_modes(), res, hz);
        let first = change(res, Some(listed_hz.unwrap_or(hz)), flags);
        if first == DISP_CHANGE_SUCCESSFUL {
            return Ok(());
        }
        // Last resort: let Windows pick the default rate for this resolution.
        if change(res, None, flags) == DISP_CHANGE_SUCCESSFUL {
            return Ok(());
        }
        if first == DISP_CHANGE_BADMODE {
            return Err(DisplayError::Unsupported { w: res.w, h: res.h });
        }
        Err(DisplayError::ChangeFailed(first.0))
    }

    pub fn set_resolution(
        res: &Resolution,
        hz: u32,
        persistence: Persistence,
    ) -> Result<(), DisplayError> {
        let flags = match persistence {
            Persistence::Permanent => CDS_UPDATEREGISTRY,
            Persistence::Temporary => CDS_TYPE(0),
        };
        apply(res, hz, flags)
    }

    /// Asks the driver whether a change would work, without changing anything.
    pub fn check_resolution(res: &Resolution, hz: u32) -> Result<(), DisplayError> {
        apply(res, hz, CDS_TEST)
    }

    /// Drops any temporary mode and returns to the one stored in the registry.
    pub fn restore_saved_mode() -> Result<(), DisplayError> {
        // SAFETY: a null DEVMODE is documented as "use the registry settings".
        let result = unsafe {
            ChangeDisplaySettingsExW(None, None, HWND::default(), CDS_TYPE(0), None)
        };
        if result == DISP_CHANGE_SUCCESSFUL {
            Ok(())
        } else {
            Err(DisplayError::ChangeFailed(result.0))
        }
    }
}

#[cfg(windows)]
pub use win::*;

#[cfg(not(windows))]
mod unsupported_os {
    use super::*;

    pub fn get_current_mode() -> Result<DisplayMode, DisplayError> {
        Err(DisplayError::EnumFailed)
    }

    pub fn supported_modes() -> Vec<DisplayMode> {
        Vec::new()
    }

    pub fn set_resolution(_: &Resolution, _: u32, _: Persistence) -> Result<(), DisplayError> {
        Err(DisplayError::ChangeFailed(-1))
    }

    pub fn check_resolution(_: &Resolution, _: u32) -> Result<(), DisplayError> {
        Err(DisplayError::ChangeFailed(-1))
    }

    pub fn restore_saved_mode() -> Result<(), DisplayError> {
        Err(DisplayError::ChangeFailed(-1))
    }
}

#[cfg(not(windows))]
pub use unsupported_os::*;

/// These talk to the real driver but never change the mode (CDS_TEST only).
/// Ignored by default because CI machines have no usable display:
/// `cargo test -p resolution-core -- --ignored`
#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    #[ignore = "needs a real display"]
    fn current_mode_is_listed_and_accepted() {
        let current = get_current_mode().unwrap();
        assert!(supported_modes().contains(&current));
        check_resolution(&current.resolution(), current.hz).unwrap();
    }

    #[test]
    #[ignore = "needs a real display"]
    fn bogus_resolution_is_reported_as_unsupported() {
        let result = check_resolution(&Resolution { w: 1234, h: 567 }, 60);
        assert!(matches!(result, Err(DisplayError::Unsupported { w: 1234, h: 567 })), "{result:?}");
    }
}
