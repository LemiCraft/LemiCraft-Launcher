import { reactive, watch } from 'vue';
import { accountStore } from './account.js';
import { notifyViolation } from './notifyWatch.js';

const POLL_INTERVAL_MS = 5 * 60 * 1000;
const SEEN_PREFIX = 'lc-seen-violations-v1:';
const seenByAccount = new Map();

function violationFingerprint(violation) {
  const value = [violation.type, violation.issuedAt, violation.endsAt, violation.reason, violation.issuedBy].join('|');
  let hash = 2166136261;
  for (let i = 0; i < value.length; i += 1) {
    hash ^= value.charCodeAt(i);
    hash = Math.imul(hash, 16777619);
  }
  return (hash >>> 0).toString(16);
}

function readSeen(accountKey) {
  if (seenByAccount.has(accountKey)) return seenByAccount.get(accountKey);
  try {
    const stored = localStorage.getItem(`${SEEN_PREFIX}${accountKey}`);
    if (stored === null) return null;
    const parsed = JSON.parse(stored);
    if (!Array.isArray(parsed)) return null;
    const seen = new Set(parsed.filter((item) => typeof item === 'string'));
    seenByAccount.set(accountKey, seen);
    return seen;
  } catch {
    return null;
  }
}

function writeSeen(accountKey, seen) {
  const recent = [...seen].slice(-300);
  const bounded = new Set(recent);
  seenByAccount.set(accountKey, bounded);
  try { localStorage.setItem(`${SEEN_PREFIX}${accountKey}`, JSON.stringify(recent)); } catch { /* Keep the in-memory baseline. */ }
}

export const violationsState = reactive({
  items: [],
  loaded: false,
  loading: false,
});

// whose punishments are in the list
let itemsOwner = '';

export async function fetchViolations() {
  if (!window.__TAURI_INTERNALS__ || !accountStore.loggedIn) {
    violationsState.items = [];
    violationsState.loaded = true;
    return;
  }
  const username = accountStore.username;
  const uuid = accountStore.uuid;
  const accountKey = encodeURIComponent(uuid || username.toLocaleLowerCase());
  violationsState.loading = true;
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    const items = await invoke('get_violations', { username });
    if (accountStore.username !== username || accountStore.uuid !== uuid || !accountStore.loggedIn) return;

    const previous = readSeen(accountKey);
    const fingerprints = items.map(violationFingerprint);
    if (previous) {
      const newlyIssued = items.filter((violation, index) => !previous.has(fingerprints[index]));
      for (const violation of newlyIssued) void notifyViolation(violation);
    }
    writeSeen(accountKey, new Set([...(previous ?? []), ...fingerprints]));
    violationsState.items = items;
    itemsOwner = accountKey;
  } catch (err) {
    console.error('failed to fetch violations:', err);
    // a network hiccup must not take down the banner of a punishment; another account's list still goes
    if (itemsOwner !== accountKey) violationsState.items = [];
  } finally {
    violationsState.loading = false;
    violationsState.loaded = true;
  }
}

let watcherStarted = false;

export function startViolationsWatcher() {
  if (watcherStarted) return;
  watcherStarted = true;
  watch(() => [accountStore.loggedIn, accountStore.username], () => fetchViolations(), { immediate: true });
  setInterval(() => {
    if (accountStore.loggedIn) void fetchViolations();
  }, POLL_INTERVAL_MS);
}
