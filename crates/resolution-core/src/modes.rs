//! Pure decision logic: no Win32 calls, so all of it is unit-testable.

use crate::config::{Config, Profile, Resolution};
use serde::Serialize;

/// A display mode as registered by the graphics driver.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct DisplayMode {
    pub w: u32,
    pub h: u32,
    pub hz: u32,
}

impl DisplayMode {
    pub fn resolution(&self) -> Resolution {
        Resolution { w: self.w, h: self.h }
    }

    fn matches(&self, res: &Resolution) -> bool {
        self.w == res.w && self.h == res.h
    }
}

/// Which of a profile's two resolutions is meant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Native,
    Custom,
}

impl Profile {
    pub fn resolution(&self, slot: Slot) -> &Resolution {
        match slot {
            Slot::Native => &self.native,
            Slot::Custom => &self.custom,
        }
    }
}

/// The switch to perform.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    pub profile_idx: usize,
    pub slot: Slot,
}

/// Registered refresh rate closest to `target_hz` for this resolution, or
/// `None` if the driver does not list the resolution at all.
///
/// Drivers often register truncated rates (360Hz as 359), so an exact match
/// cannot be relied on. Ties go to the higher rate.
pub fn nearest_hz(modes: &[DisplayMode], res: &Resolution, target_hz: u32) -> Option<u32> {
    modes
        .iter()
        .filter(|m| m.matches(res))
        .map(|m| m.hz)
        .min_by_key(|hz| (hz.abs_diff(target_hz), std::cmp::Reverse(*hz)))
}

/// Decides what to switch to. `requested` forces a slot; `None` toggles.
///
/// Two profiles may share a resolution (1920x1080 is a common custom choice),
/// so matching the current resolution alone is ambiguous. Profiles whose native
/// resolution this display supports win, then the last active profile.
/// If nothing matches, e.g. a game left an odd mode behind, go back to native.
pub fn plan_switch(
    config: &Config,
    current: &Resolution,
    modes: &[DisplayMode],
    requested: Option<Slot>,
) -> Plan {
    let active = config.active_idx.min(config.profiles.len() - 1);
    let mut order: Vec<usize> = (0..config.profiles.len()).collect();
    order.sort_by_key(|&i| (!fits_display(&config.profiles[i], modes), i != active));

    let matched = order
        .iter()
        .find_map(|&i| current_slot(&config.profiles[i], current).map(|slot| (i, slot)));

    let (profile_idx, toggled) = match matched {
        Some((i, Slot::Native)) => (i, Slot::Custom),
        Some((i, Slot::Custom)) => (i, Slot::Native),
        None => (order[0], Slot::Native),
    };

    Plan { profile_idx, slot: requested.unwrap_or(toggled) }
}

fn current_slot(profile: &Profile, current: &Resolution) -> Option<Slot> {
    [Slot::Native, Slot::Custom]
        .into_iter()
        .find(|&slot| profile.resolution(slot) == current)
}

fn fits_display(profile: &Profile, modes: &[DisplayMode]) -> bool {
    modes.is_empty() || modes.iter().any(|m| m.matches(&profile.native))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn res(w: u32, h: u32) -> Resolution {
        Resolution { w, h }
    }

    fn mode(w: u32, h: u32, hz: u32) -> DisplayMode {
        DisplayMode { w, h, hz }
    }

    fn config(active_idx: usize, a: [(u32, u32); 2], b: [(u32, u32); 2]) -> Config {
        let profile = |name: &str, r: [(u32, u32); 2]| Profile {
            name: name.into(),
            native: res(r[0].0, r[0].1),
            custom: res(r[1].0, r[1].1),
            hz: 240,
        };
        Config { active_idx, profiles: [profile("A", a), profile("B", b)] }
    }

    const SHARED_CUSTOM: [[(u32, u32); 2]; 2] =
        [[(2560, 1440), (1920, 1080)], [(3840, 2160), (1920, 1080)]];

    #[test]
    fn nearest_hz_handles_truncated_rates() {
        let modes = [mode(2560, 1440, 60), mode(2560, 1440, 359), mode(1920, 1080, 360)];
        assert_eq!(nearest_hz(&modes, &res(2560, 1440), 360), Some(359));
    }

    #[test]
    fn nearest_hz_prefers_higher_rate_on_tie() {
        let modes = [mode(800, 600, 60), mode(800, 600, 120)];
        assert_eq!(nearest_hz(&modes, &res(800, 600), 90), Some(120));
    }

    #[test]
    fn nearest_hz_is_none_for_unlisted_resolution() {
        assert_eq!(nearest_hz(&[mode(1920, 1080, 60)], &res(2304, 1440), 360), None);
    }

    #[test]
    fn toggles_both_ways() {
        let c = config(0, [(1920, 1080), (1380, 1080)], [(2560, 1440), (1840, 1440)]);
        let to_custom = plan_switch(&c, &res(1920, 1080), &[], None);
        assert_eq!(to_custom, Plan { profile_idx: 0, slot: Slot::Custom });
        let to_native = plan_switch(&c, &res(1380, 1080), &[], None);
        assert_eq!(to_native, Plan { profile_idx: 0, slot: Slot::Native });
    }

    #[test]
    fn follows_a_monitor_swap() {
        let c = config(0, [(1920, 1080), (1380, 1080)], [(2560, 1440), (1840, 1440)]);
        let plan = plan_switch(&c, &res(2560, 1440), &[mode(2560, 1440, 360)], None);
        assert_eq!(plan, Plan { profile_idx: 1, slot: Slot::Custom });
    }

    #[test]
    fn shared_resolution_uses_active_profile() {
        let c = config(1, SHARED_CUSTOM[0], SHARED_CUSTOM[1]);
        let plan = plan_switch(&c, &res(1920, 1080), &[], None);
        assert_eq!(plan, Plan { profile_idx: 1, slot: Slot::Native });
    }

    #[test]
    fn shared_resolution_skips_profile_the_display_cannot_show() {
        let c = config(1, SHARED_CUSTOM[0], SHARED_CUSTOM[1]);
        let modes = [mode(2560, 1440, 240), mode(1920, 1080, 240)];
        let plan = plan_switch(&c, &res(1920, 1080), &modes, None);
        assert_eq!(plan, Plan { profile_idx: 0, slot: Slot::Native });
    }

    #[test]
    fn unknown_resolution_returns_to_native() {
        let c = config(1, [(1920, 1080), (1380, 1080)], [(2560, 1440), (1840, 1440)]);
        let plan = plan_switch(&c, &res(1280, 960), &[], None);
        assert_eq!(plan, Plan { profile_idx: 1, slot: Slot::Native });
    }

    #[test]
    fn requested_slot_overrides_toggle() {
        let c = config(0, [(1920, 1080), (1380, 1080)], [(2560, 1440), (1840, 1440)]);
        let plan = plan_switch(&c, &res(1920, 1080), &[], Some(Slot::Native));
        assert_eq!(plan, Plan { profile_idx: 0, slot: Slot::Native });
    }

    #[test]
    fn out_of_range_active_index_is_clamped() {
        let c = config(9, SHARED_CUSTOM[0], SHARED_CUSTOM[1]);
        assert_eq!(plan_switch(&c, &res(640, 480), &[], None).profile_idx, 1);
    }
}
