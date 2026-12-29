import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  describeSupport, findProblem, firstRunConfig, isDirty, nearestHz, uniqueResolutions, withProfile,
} from '../frontend/logic.js';

const config = Object.freeze({
  activeIdx: 0,
  profiles: [
    { name: 'A', native: { w: 1920, h: 1080 }, custom: { w: 1380, h: 1080 }, hz: 610 },
    { name: 'B', native: { w: 2560, h: 1440 }, custom: { w: 1840, h: 1440 }, hz: 360 },
  ],
});
const modes = [
  { w: 1920, h: 1080, hz: 610 }, { w: 1920, h: 1080, hz: 60 }, { w: 1380, h: 1080, hz: 359 },
];

test('withProfile returns a changed copy', () => {
  const next = withProfile(config, 1, { hz: 144 });
  assert.equal(next.profiles[1].hz, 144);
  assert.equal(config.profiles[1].hz, 360);
  assert.equal(next.profiles[0], config.profiles[0]);
});

test('isDirty sees edits in either tab, but not switching tabs', () => {
  assert.equal(isDirty({ ...config, activeIdx: 1 }, config), false);
  assert.equal(isDirty(withProfile(config, 1, { custom: { w: 1, h: 1 } }), config), true);
  assert.equal(isDirty(withProfile(config, 0, { name: 'X' }), config), true);
});

test('a first run can be saved without edits', () => {
  assert.equal(isDirty(config, null), true);
});

test('findProblem rejects empty, fractional and out-of-range values', () => {
  assert.equal(findProblem(config), null);
  for (const w of [0, -5, 1920.5, NaN, 99999]) {
    assert.match(findProblem(withProfile(config, 1, { native: { w, h: 1080 } })), /^B: check native/);
  }
  assert.match(findProblem(withProfile(config, 0, { hz: 0 })), /refresh/);
  assert.match(findProblem(withProfile(config, 0, { name: ' ' })), /name/);
});

test('nearestHz matches the Rust rule', () => {
  assert.equal(nearestHz(modes, { w: 1380, h: 1080 }, 360), 359);
  assert.equal(nearestHz([{ w: 8, h: 6, hz: 60 }, { w: 8, h: 6, hz: 120 }], { w: 8, h: 6 }, 90), 120);
  assert.equal(nearestHz(modes, { w: 2304, h: 1440 }, 360), null);
});

test('describeSupport warns about missing modes and lower rates', () => {
  const at = (w, h, hz) => describeSupport(modes, { w, h }, hz);
  assert.deepEqual(at(1920, 1080, 610), { supported: true, warn: false, text: '610Hz ok' });
  assert.deepEqual(at(1380, 1080, 360), { supported: true, warn: false, text: '359Hz ok' });
  assert.deepEqual(at(1380, 1080, 610), { supported: true, warn: true, text: 'runs at 359Hz' });
  assert.deepEqual(at(2304, 1440, 360), { supported: false, warn: true, text: 'not on this display' });
  assert.equal(at(0, 0, 60).supported, false);
});

test('uniqueResolutions keeps order and drops repeats', () => {
  assert.deepEqual(uniqueResolutions(modes), [{ w: 1920, h: 1080 }, { w: 1380, h: 1080 }]);
});

test('firstRunConfig adopts the connected display', () => {
  const first = firstRunConfig(config, { w: 3440, h: 1440, hz: 175 }).profiles[0];
  assert.deepEqual([first.native, first.hz], [{ w: 3440, h: 1440 }, 175]);
  assert.equal(firstRunConfig(config, null), config);
});
