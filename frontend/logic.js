// Pure functions only: no DOM and no Tauri, so Node can test them directly.

export const MAX_DIMENSION = 16384;
export const MAX_HZ = 2000;
export const MAX_NAME_LENGTH = 40;

const isIntBetween = (n, min, max) => Number.isInteger(n) && n >= min && n <= max;
const sameResolution = (a, b) => a.w === b.w && a.h === b.h;

export const formatResolution = ({ w, h }) => `${w}×${h}`;

/** Copy of `config` with some fields of one profile replaced. */
export function withProfile(config, idx, patch) {
  return {
    ...config,
    profiles: config.profiles.map((p, i) => (i === idx ? { ...p, ...patch } : p)),
  };
}

export function isResolutionValid({ w, h }) {
  return isIntBetween(w, 1, MAX_DIMENSION) && isIntBetween(h, 1, MAX_DIMENSION);
}

export const isHzValid = (hz) => isIntBetween(hz, 1, MAX_HZ);

/** First problem in any profile, or null. Also covers the tab not on screen. */
export function findProblem(config) {
  for (const { name, native, custom, hz } of config.profiles) {
    if (!name.trim()) return 'Profile name is empty';
    if (!isResolutionValid(native)) return `${name}: check native size`;
    if (!isResolutionValid(custom)) return `${name}: check custom size`;
    if (!isHzValid(hz)) return `${name}: check refresh rate`;
  }
  return null;
}

/** `saved` is null until something has been saved, so a first run is dirty. */
export function isDirty(config, saved) {
  if (!saved) return true;
  return config.profiles.some((p, i) => {
    const s = saved.profiles[i];
    return p.name !== s.name || p.hz !== s.hz ||
      !sameResolution(p.native, s.native) || !sameResolution(p.custom, s.custom);
  });
}

export function uniqueResolutions(modes) {
  return modes
    .filter((m, i) => modes.findIndex((other) => sameResolution(m, other)) === i)
    .map(({ w, h }) => ({ w, h }));
}

/** Same rule as nearest_hz in resolution-core: closest rate, ties go up. */
export function nearestHz(modes, resolution, targetHz) {
  return modes
    .filter((m) => sameResolution(m, resolution))
    .map((m) => m.hz)
    .reduce((best, hz) => {
      if (best === null) return hz;
      const diff = Math.abs(hz - targetHz) - Math.abs(best - targetHz);
      return diff < 0 || (diff === 0 && hz > best) ? hz : best;
    }, null);
}

/** What the connected display makes of a resolution, for the hint in the UI. */
export function describeSupport(modes, resolution, hz) {
  if (!isResolutionValid(resolution) || !isHzValid(hz) || modes.length === 0) {
    return { supported: false, warn: false, text: '' };
  }
  const actualHz = nearestHz(modes, resolution, hz);
  if (actualHz === null) return { supported: false, warn: true, text: 'not on this display' };
  // One off is only the driver truncating a fractional rate, e.g. 359 for 360.
  const warn = Math.abs(actualHz - hz) > 1;
  return { supported: true, warn, text: warn ? `runs at ${actualHz}Hz` : `${actualHz}Hz ok` };
}

/** Defaults with the first profile matched to the connected display. */
export function firstRunConfig(defaults, current) {
  if (!current) return defaults;
  return withProfile(defaults, 0, { native: { w: current.w, h: current.h }, hz: current.hz });
}
