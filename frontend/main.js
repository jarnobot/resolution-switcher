import {
  MAX_NAME_LENGTH, describeSupport, findProblem, firstRunConfig, formatResolution,
  isDirty, uniqueResolutions, withProfile,
} from './logic.js';

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const TOAST_MS = 1800;
const $ = (id) => document.getElementById(id);

// ── State ────────────────────────────────────────────────────────────────────
let config = null;                          // what the form shows, edits included
let saved = null;                           // what is on disk, null if nothing is
let display = { current: null, modes: [] }; // the connected primary display
let previewTimer = null;
let previewBusy = false;                    // a switch is on its way
let loadFailed = false;
let toastTimer = null;

// ── DOM refs ─────────────────────────────────────────────────────────────────
const tabs = [...document.querySelectorAll('.tab')].map((el) => ({
  el,
  label: el.querySelector('.tab-label'),
  spec: el.querySelector('[data-tab-spec]'),
}));
const groups = [['native', 'nw', 'nh'], ['custom', 'cw', 'ch']].map(([kind, w, h]) => {
  const el = document.querySelector(`[data-kind="${kind}"]`);
  return {
    kind,
    w: $(w),
    h: $(h),
    tag: el.querySelector('[data-tag]'),
    pick: el.querySelector('[data-pick]'),
    test: el.querySelector('[data-test]'),
  };
});
const hzInput = $('hz');
const saveBtn = $('save');

const activeProfile = () => config.profiles[config.activeIdx];

// ── Rendering ────────────────────────────────────────────────────────────────
function setStatus(text, kind) {
  $('status-text').textContent = text;
  $('status-text').title = text;
  $('status').className = `status ${kind}`;
}

/** Everything derived from state, but not the inputs: safe while typing. */
function render() {
  tabs.forEach(({ el, label, spec }, i) => {
    const p = config.profiles[i];
    const active = i === config.activeIdx;
    el.classList.toggle('active', active);
    el.setAttribute('aria-selected', active);
    // Only the open tab's name is editable; clicking the other one opens it.
    if (active) label.setAttribute('contenteditable', 'plaintext-only');
    else label.removeAttribute('contenteditable');
    if (document.activeElement !== label) label.textContent = p.name;
    spec.textContent = `${formatResolution(p.native)} · ${p.hz}Hz`;
  });

  const profile = activeProfile();
  groups.forEach(({ kind, tag, test }) => {
    const support = describeSupport(display.modes, profile[kind], profile.hz);
    tag.textContent = support.text;
    tag.classList.toggle('warn', support.warn);
    test.disabled = !support.supported || previewBusy || previewTimer !== null;
  });

  const problem = findProblem(config);
  const dirty = isDirty(config, saved);
  saveBtn.disabled = Boolean(problem) || !dirty;
  if (problem) setStatus(problem, 'error');
  else if (loadFailed) setStatus('Saved profiles unreadable, showing defaults', 'error');
  else if (dirty) setStatus('Unsaved changes', '');
  else if (display.current) {
    setStatus(`Now ${formatResolution(display.current)} @ ${display.current.hz}Hz`, 'ok');
  } else setStatus('Saved', 'ok');
}

function fillForm() {
  const profile = activeProfile();
  groups.forEach(({ kind, w, h }) => {
    w.value = profile[kind].w;
    h.value = profile[kind].h;
  });
  hzInput.value = profile.hz;
  render();
}

function fillPickers() {
  const resolutions = uniqueResolutions(display.modes);
  groups.forEach(({ pick }) => {
    pick.replaceChildren(
      new Option('Pick', '', true, true),
      ...resolutions.map((r) => new Option(formatResolution(r), `${r.w}x${r.h}`)),
    );
    pick.options[0].hidden = true;
    pick.disabled = resolutions.length === 0;
  });
}

function showToast(text) {
  const toast = $('toast');
  toast.textContent = text;
  toast.classList.add('show');
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => toast.classList.remove('show'), TOAST_MS);
}

// ── Actions ──────────────────────────────────────────────────────────────────
function editProfile(patch) {
  config = withProfile(config, config.activeIdx, patch);
  render();
}

function openTab(idx) {
  if (idx === config.activeIdx) return;
  config = { ...config, activeIdx: idx };
  fillForm();
}

async function refreshDisplay() {
  try {
    display = await invoke('get_display_info');
  } catch (err) {
    console.error('Could not read display info:', err);
    display = { current: null, modes: [] };
  }
  fillPickers();
}

async function save() {
  if (saveBtn.disabled || previewBusy || previewTimer !== null) return;
  const snapshot = config;
  try {
    await invoke('save_config', { config: snapshot });
    saved = snapshot;
    loadFailed = false;
    render();
    showToast('Saved');
  } catch (err) {
    console.error(err);
    setStatus(`Save failed: ${err}`, 'error');
  }
}

function endPreview() {
  clearInterval(previewTimer);
  previewTimer = null;
  $('preview-bar').hidden = true;
  $('save-bar').hidden = false;
}

async function startPreview(kind) {
  if (previewBusy) return;
  previewBusy = true;
  render();
  const { hz, [kind]: resolution } = activeProfile();
  try {
    const seconds = await invoke('start_preview', { resolution, hz });
    previewBusy = false;
    const deadline = Date.now() + seconds * 1000;
    const tick = () => {
      const left = Math.max(0, Math.ceil((deadline - Date.now()) / 1000));
      $('preview-text').textContent = `${formatResolution(resolution)} · back in ${left}s`;
    };
    clearInterval(previewTimer);
    previewTimer = setInterval(tick, 250);
    tick();
    $('toast').classList.remove('show');
    $('save-bar').hidden = true;
    $('preview-bar').hidden = false;
    $('preview-revert').focus();
    render();
  } catch (err) {
    previewBusy = false;
    endPreview();
    render();
    setStatus(String(err), 'error');
  }
}

async function finishPreview(command) {
  if (previewBusy) return;
  previewBusy = true;
  let error = null;
  try {
    const result = await invoke(command);
    if (result === false) error = 'Too late, the test had already ended';
  } catch (err) {
    error = err;
  }
  previewBusy = false;
  endPreview();
  await refreshDisplay();
  render();
  if (error) setStatus(String(error), 'error');
}

// ── Events ───────────────────────────────────────────────────────────────────
function bindTabs() {
  tabs.forEach(({ el, label }, i) => {
    el.addEventListener('click', () => openTab(i));
    el.addEventListener('keydown', (e) => {
      if (e.target !== el || (e.key !== 'Enter' && e.key !== ' ')) return;
      e.preventDefault();
      openTab(i);
    });

    const rename = (name) => {
      config = withProfile(config, i, { name });
      render();
    };
    let nameBefore = '';
    label.addEventListener('focus', () => { nameBefore = config.profiles[i].name; });
    label.addEventListener('input', () => {
      rename(label.textContent.trim().slice(0, MAX_NAME_LENGTH) || nameBefore);
    });
    label.addEventListener('keydown', (e) => {
      if (e.key === 'Escape') rename(nameBefore);
      if (e.key !== 'Escape' && e.key !== 'Enter') return;
      e.preventDefault();
      e.stopPropagation();
      label.blur();
    });
    label.addEventListener('blur', () => {
      label.textContent = config.profiles[i].name;
    });
  });
}

function bindForm() {
  groups.forEach(({ kind, w, h, pick, test }) => {
    const readSize = () => editProfile({ [kind]: { w: Number(w.value), h: Number(h.value) } });
    [w, h].forEach((input) => input.addEventListener('input', readSize));
    pick.addEventListener('change', () => {
      [w.value, h.value] = pick.value.split('x');
      pick.selectedIndex = 0;
      readSize();
    });
    test.addEventListener('click', () => startPreview(kind));
  });
  hzInput.addEventListener('input', () => editProfile({ hz: Number(hzInput.value) }));
  document.querySelectorAll('input').forEach((input) => {
    input.addEventListener('focus', () => input.select());
  });
}

function bindWindow() {
  $('btn-minimize').addEventListener('click', () => invoke('minimize_window'));
  $('btn-close').addEventListener('click', () => invoke('close_window'));
  saveBtn.addEventListener('click', save);
  $('preview-keep').addEventListener('click', () => finishPreview('keep_preview'));
  $('preview-revert').addEventListener('click', () => finishPreview('revert_preview'));

  document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && previewTimer !== null) finishPreview('revert_preview');
    const inInput = document.activeElement.tagName === 'INPUT';
    if (e.key === 'Enter' && (inInput || e.ctrlKey || e.metaKey)) save();
  });

  // The monitor may have been swapped or toggled while we were in the background.
  window.addEventListener('focus', async () => {
    if (previewBusy || previewTimer !== null) return;
    await refreshDisplay();
    render();
  });
}

// ── Init ─────────────────────────────────────────────────────────────────────
async function loadConfig() {
  try {
    saved = await invoke('load_config');
    return saved;
  } catch (err) {
    console.error('Could not load config:', err);
    loadFailed = true;
    return null;
  }
}

async function init() {
  await refreshDisplay();
  const loaded = await loadConfig();
  config = loaded ?? firstRunConfig(await invoke('default_config'), display.current);
  bindTabs();
  bindForm();
  bindWindow();
  await listen('preview-reverted', async ({ payload }) => {
    endPreview();
    await refreshDisplay();
    render();
    if (payload) setStatus(payload, 'error');
  });
  fillForm();
}

init().catch((err) => {
  console.error(err);
  setStatus(`Could not start: ${err}`, 'error');
});
