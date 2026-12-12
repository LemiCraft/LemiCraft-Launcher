import { parseDeepLink } from '../utils/deepLink.js';
import { requestPage } from './navigate.js';
import { newsState } from './news.js';
import { profileView } from './profile.js';
import { reactive } from 'vue';
import { showProgress, hideProgress } from './progressToast.js';

export const modsState = reactive({
  loaded: false,
  loading: false,
  error: '',
  catalog: [],
  installed: {},
  individualMods: {},
  packModIds: [],
  officialPack: null,
  installedOfficialVersion: null,
  busyIds: [],
  applying: false,
  pendingImportCode: null,
  highlightPackInstall: false,
  installedImportModIds: [],
});

// Set when the Home "no mods" banner sends the user here; ModsView pulses the pack button once, then clears it
export function triggerPackHighlight() {
  modsState.highlightPackInstall = true;
}

// Local-only check (no network) for the Home banner: real, non-dependency mods installed?
export async function hasNoMods() {
  const [info, packVersion, importIds] = await Promise.all([
    withInvoke((invoke) => invoke('get_installed_mods')),
    withInvoke((invoke) => invoke('get_installed_official_pack_version')),
    withInvoke((invoke) => invoke('get_installed_import_bundle')),
  ]);
  const realMods = Object.keys(info?.individual ?? {}).filter((id) => id !== 'fabric-api');
  return realMods.length === 0 && !packVersion && !importIds?.length;
}

async function withInvoke(fn) {
  if (!window.__TAURI_INTERNALS__) return null;
  const { invoke } = await import('@tauri-apps/api/core');
  return fn(invoke);
}

let listenersStarted = false;

export async function startModsProgressListener() {
  if (listenersStarted || !window.__TAURI_INTERNALS__) return;
  listenersStarted = true;
  const { listen } = await import('@tauri-apps/api/event');
  await listen('mods-progress', (event) => {
    const p = event.payload;
    if (p.stage === 'downloading-pack') {
      showProgress('Скачиваю сборку...');
    } else if (p.stage === 'extracting-pack') {
      showProgress('Распаковываю сборку...');
    } else if (p.total) {
      const name = modsState.catalog.find((m) => m.id === p.id)?.name || p.id;
      showProgress(`${p.current}/${p.total} — ${name}`, Math.round((p.current / p.total) * 100));
    } else {
      showProgress('Применяю...');
    }
  });
}

let deepLinkListenerStarted = false;

function handleDeepLink(url) {
  const link = parseDeepLink(url);
  if (!link) return;
  if (link.type === 'import') modsState.pendingImportCode = link.code;
  else if (link.type === 'news') {
    newsState.pendingOpenId = link.id;
    requestPage('home');
  } else if (link.type === 'profile') {
    profileView.nick = link.nick;
    requestPage('profile');
  } else if (link.type === 'page') requestPage(link.page);
}

export async function startDeepLinkListener() {
  if (deepLinkListenerStarted || !window.__TAURI_INTERNALS__) return;
  deepLinkListenerStarted = true;
  const { listen } = await import('@tauri-apps/api/event');
  await listen('deep-link-url', (event) => handleDeepLink(event.payload));
  // A link that launched the app arrived before this listener existed
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    handleDeepLink(await invoke('take_pending_deep_link'));
  } catch {}
}

export async function refreshInstalledMods() {
  const info = (await withInvoke((invoke) => invoke('get_installed_mods'))) ?? { individual: {}, pack_ids: [] };
  modsState.individualMods = info.individual;
  modsState.packModIds = info.pack_ids;
  modsState.installed = { ...Object.fromEntries(info.pack_ids.map((id) => [id, null])), ...info.individual };
}

// A mod present only via the official pack has no per-id file ownership: it's removed only with the whole pack (see uninstall_mod)
export function isPackOnly(id) {
  return modsState.packModIds.includes(id) && !(id in modsState.individualMods);
}

export async function loadModCatalog({ force = false } = {}) {
  if (!window.__TAURI_INTERNALS__) return;
  if (modsState.loaded && !force) return;

  if (!modsState.loaded) {
    try {
      const cached = await withInvoke((invoke) => invoke('get_cached_mod_catalog'));
      if (cached?.length) modsState.catalog = cached;
    } catch {}
  }

  if (modsState.catalog.length === 0) modsState.loading = true;
  modsState.error = '';
  try {
    const [catalog] = await Promise.all([withInvoke((invoke) => invoke('get_mod_catalog')), refreshInstalledMods()]);
    modsState.catalog = catalog ?? [];
  } catch (err) {
    modsState.error = String(err);
  } finally {
    modsState.loading = false;
    modsState.loaded = true;
  }
}

export async function loadOfficialPack() {
  const [pack, installedVersion] = await Promise.all([
    withInvoke((invoke) => invoke('get_official_pack')),
    withInvoke((invoke) => invoke('get_installed_official_pack_version')),
  ]);
  modsState.officialPack = pack ?? null;
  modsState.installedOfficialVersion = installedVersion ?? null;
}

export async function loadInstalledImportBundle() {
  const ids = await withInvoke((invoke) => invoke('get_installed_import_bundle'));
  modsState.installedImportModIds = ids ?? [];
}

export async function applyOfficialPack() {
  const pack = modsState.officialPack;
  if (!pack || modsState.applying) return;
  modsState.applying = true;
  showProgress('Скачиваю сборку...');
  try {
    await withInvoke((invoke) =>
      invoke('apply_official_pack', {
        downloadUrl: pack.download_url,
        version: pack.version,
        minimalMods: pack.minimal_mods,
        fileSize: pack.file_size,
      }),
    );
    modsState.installedOfficialVersion = pack.version;
    await refreshInstalledMods();
  } finally {
    modsState.applying = false;
    hideProgress();
  }
}

export async function uninstallOfficialPack() {
  if (modsState.applying) return;
  modsState.applying = true;
  try {
    await withInvoke((invoke) => invoke('uninstall_official_pack'));
    modsState.installedOfficialVersion = null;
    await refreshInstalledMods();
  } finally {
    modsState.applying = false;
  }
}

export async function installModIds(ids) {
  if (modsState.applying || ids.length === 0) return;
  modsState.applying = true;
  modsState.busyIds = ids;
  showProgress('Применяю...');
  try {
    await withInvoke((invoke) => invoke('install_mods', { ids }));
    await refreshInstalledMods();
  } finally {
    modsState.applying = false;
    modsState.busyIds = [];
    hideProgress();
  }
}

export async function uninstallModId(id) {
  if (modsState.applying) return;
  modsState.applying = true;
  modsState.busyIds = [id];
  try {
    await withInvoke((invoke) => invoke('uninstall_mod', { id }));
    await refreshInstalledMods();
  } finally {
    modsState.applying = false;
    modsState.busyIds = [];
  }
}

export async function previewImportCode(code) {
  return withInvoke((invoke) => invoke('preview_import_code', { code }));
}

// One download for the whole code instead of one per mod (rate limits); tracked as a unit like the official pack, so not individually toggleable
export async function applyImportCode(code, ids) {
  if (modsState.applying || ids.length === 0) return;
  modsState.applying = true;
  modsState.busyIds = ids;
  showProgress('Скачиваю набор...');
  try {
    await withInvoke((invoke) => invoke('apply_import_bundle', { code, modIds: ids }));
    modsState.installedImportModIds = ids;
    await refreshInstalledMods();
  } finally {
    modsState.applying = false;
    modsState.busyIds = [];
    hideProgress();
  }
}

// A pack dropped on the window: its bytes go to the backend, which keeps them as a file and returns the path
// the same limit as the backend's MAX_DROPPED_PACK_BYTES
const MAX_DROPPED_PACK_BYTES = 600 * 1024 * 1024;

export async function stageMrpack(file) {
  if (file.size > MAX_DROPPED_PACK_BYTES) throw 'Файл слишком большой для набора';
  const bytes = new Uint8Array(await file.arrayBuffer());
  return withInvoke((invoke) => invoke('stage_mrpack', bytes));
}

// A pack by its Modrinth link: the newest version for this game is downloaded and then used like a chosen file
export async function stageModrinthPack(link) {
  return withInvoke((invoke) => invoke('stage_modrinth_pack', { link }));
}

// { project, current, latest } when the pack installed by a link has a newer version
export async function checkModrinthPackUpdate() {
  if (!window.__TAURI_INTERNALS__) return null;
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    return await invoke('check_modrinth_pack_update');
  } catch {
    return null;
  }
}

// { name, version, from_link } of the installed Modrinth pack, null for a set of a code
export async function getInstalledPack() {
  if (!window.__TAURI_INTERNALS__) return null;
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    return await invoke('installed_pack');
  } catch {
    return null;
  }
}

// The check asked by the player: { project, current, latest, changelog } or null when up to date; throws with the reason
export async function recheckModrinthPack() {
  return withInvoke((invoke) => invoke('recheck_modrinth_pack'));
}

// A Modrinth pack (.mrpack) from a file: the preview says what it holds and whether it fits the game
export async function previewMrpack(path) {
  return withInvoke((invoke) => invoke('preview_mrpack', { path }));
}

// Installed and removed like a code's set (one set at a time), so it shares the import bundle state
export async function applyMrpack(path) {
  if (modsState.applying) return null;
  modsState.applying = true;
  showProgress('Готовлю набор...');
  try {
    const outcome = await withInvoke((invoke) => invoke('apply_mrpack', { path }));
    modsState.installedImportModIds = outcome?.mod_ids ?? [];
    await refreshInstalledMods();
    return outcome;
  } finally {
    modsState.applying = false;
    hideProgress();
  }
}

export async function uninstallImportBundle() {
  if (modsState.applying) return;
  modsState.applying = true;
  try {
    await withInvoke((invoke) => invoke('uninstall_import_bundle'));
    modsState.installedImportModIds = [];
    await refreshInstalledMods();
  } finally {
    modsState.applying = false;
  }
}
