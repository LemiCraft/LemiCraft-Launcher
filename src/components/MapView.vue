<script setup>
import { SITE } from '../config.js';
import { computed, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue';
import { accountStore } from '../store/account.js';
import { pushNotification } from '../store/notifications.js';
import { copyText } from '../utils/clipboard.js';

// The page of the site in embed mode: it takes a few commands of the launcher and answers with its state
const MAP_URL = `${SITE}/map?embed=1`;

const frameEl = ref(null);
const toolsEl = ref(null);
const loaded = ref(false);
// the buttons show up only when the page has said that it listens (an old page or a dev server never does)
const ready = ref(false);
const state = reactive({ world: '', mode: '', x: null, z: null, online: [], following: null, locked: false });

function send(message) {
  frameEl.value?.contentWindow?.postMessage(message, SITE);
}

const me = computed(() => (accountStore.loggedIn ? accountStore.username : ''));
const meOnline = computed(() => !!me.value && state.online.some((p) => String(p?.name).toLowerCase() === me.value.toLowerCase()));
const following = computed(() => !!state.following);

// While the map holds the mouse, the cursor is hidden over the whole launcher: the embedded browser hides it only over
// the map, and it showed up as soon as the mouse left it, while the camera went on turning
// and the window keeps the cursor inside itself too, so that it does not wander off while the camera turns
// held inside the map itself (its place on the screen, in physical pixels), not inside the whole window
// the calls go one after another: a slow "hold" must not land after the "release" that came later
let cursorQueue = Promise.resolve();
function holdCursor(hold) {
  cursorQueue = cursorQueue.then(() => applyCursor(hold)).catch(() => {});
  return cursorQueue;
}
async function applyCursor(hold) {
  if (!window.__TAURI_INTERNALS__) return;
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    let rect = null;
    if (hold && frameEl.value) {
      const { getCurrentWindow } = await import('@tauri-apps/api/window');
      const origin = await getCurrentWindow().innerPosition();
      const box = frameEl.value.getBoundingClientRect();
      const scale = window.devicePixelRatio || 1;
      rect = {
        left: Math.round(origin.x + box.left * scale),
        top: Math.round(origin.y + box.top * scale),
        right: Math.round(origin.x + box.right * scale),
        bottom: Math.round(origin.y + box.bottom * scale),
      };
    }
    // let go of it meanwhile: nothing is held any more
    if (hold && !state.locked) return;
    await invoke('hold_cursor', { hold, rect });
  } catch {}
}
watch(
  () => state.locked,
  (locked) => {
    document.documentElement.classList.toggle('pointer-locked', locked);
    holdCursor(locked);
  },
);
let stopFocusWatch = null;
let unmounted = false;

let focusAsked = false;
function onMessage(event) {
  if (event.origin !== SITE || event.source !== frameEl.value?.contentWindow) return;
  const data = event.data;
  if (!data || typeof data.type !== 'string') return;
  if (data.type === 'lc:ready') ready.value = true;
  else if (data.type === 'lc:state') {
    state.world = String(data.world ?? '');
    state.mode = String(data.mode ?? '');
    state.x = Number.isFinite(data.x) ? data.x : null;
    state.z = Number.isFinite(data.z) ? data.z : null;
    state.online = Array.isArray(data.online) ? data.online.slice(0, 500) : [];
    state.following = typeof data.following === 'string' && data.following ? data.following : null;
  } else if (data.type === 'lc:pointerLock') {
    state.locked = data.locked === true;
  } else if (data.type === 'lc:focus' && focusAsked) {
    focusAsked = false;
    if (data.found === false) pushNotification('Вас сейчас нет на сервере', 'warn');
  } else if (data.type === 'lc:openExternal' && typeof data.url === 'string') {
    openSitePage(data.url);
  } else if (data.type === 'lc:share' && typeof data.url === 'string' && data.url.startsWith(`${SITE}/`)) {
    copyText(data.url).then((ok) => (ok ? pushNotification('Ссылка на это место скопирована') : pushNotification('Не удалось скопировать', 'error')));
  }
}

function findMe() {
  if (!meOnline.value) return;
  focusAsked = true;
  send({ type: 'lc:focusPlayer', name: me.value });
}
function toggleFollow() {
  send({ type: 'lc:follow', name: following.value ? null : me.value });
}
function share() {
  send({ type: 'lc:getShareUrl' });
}

// territories of the player, from the public list of the site (asked through the backend)
const claimsOpen = ref(false);
const claims = ref(null);
const claimsLoading = ref(false);
const claimsError = ref('');
async function toggleClaims() {
  claimsOpen.value = !claimsOpen.value;
  if (!claimsOpen.value || !me.value || claims.value || claimsLoading.value || !window.__TAURI_INTERNALS__) return;
  claimsLoading.value = true;
  claimsError.value = '';
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    claims.value = await invoke('get_my_claims', { nick: me.value });
  } catch (err) {
    claimsError.value = String(err);
  } finally {
    claimsLoading.value = false;
  }
}
function flyToClaim(claim) {
  send({ type: 'lc:flyTo', world: claim.world, x: claim.x, z: claim.z });
  claimsOpen.value = false;
}
// a territory is drawn on the site, where the player is signed in: the browser opens on the place the camera looks at
const WORLDS = ['world', 'world_nether', 'world_the_end'];
function createInBrowser() {
  claimsOpen.value = false;
  const place = WORLDS.includes(state.world) && state.x !== null && state.z !== null ? `?world=${state.world}&x=${Math.round(state.x)}&z=${Math.round(state.z)}` : '';
  openSitePage(`${SITE}/map${place}`);
}
const KINDS = { city: 'Город', territory: 'Территория' };

// a click inside the map does not reach this page, but the window loses its focus then
function closeClaims() {
  claimsOpen.value = false;
}
function onPointerDown(event) {
  if (claimsOpen.value && toolsEl.value && !toolsEl.value.contains(event.target)) claimsOpen.value = false;
}
onMounted(async () => {
  // the listeners come first: the page may answer as soon as it has loaded
  window.addEventListener('message', onMessage);
  window.addEventListener('blur', closeClaims);
  document.addEventListener('pointerdown', onPointerDown);
  // the window losing the focus (alt-tab) lets the cursor go; the map has been told by the browser to release too
  if (window.__TAURI_INTERNALS__) {
    const { getCurrentWindow } = await import('@tauri-apps/api/window');
    const stop = await getCurrentWindow().onFocusChanged(({ payload: focused }) => {
      if (!focused) holdCursor(false);
    });
    // the page may have been left while this was being set up
    if (unmounted) stop();
    else stopFocusWatch = stop;
  }
});
onBeforeUnmount(() => {
  unmounted = true;
  stopFocusWatch?.();
  document.documentElement.classList.remove('pointer-locked');
  holdCursor(false);
  window.removeEventListener('message', onMessage);
  window.removeEventListener('blur', closeClaims);
  document.removeEventListener('pointerdown', onPointerDown);
});

// only the map page of the site opens, whatever the page asks for
async function openSitePage(url) {
  if (url !== `${SITE}/map` && !url.startsWith(`${SITE}/map?`)) return;
  if (!window.__TAURI_INTERNALS__) return;
  const { invoke } = await import('@tauri-apps/api/core');
  await invoke('open_external', { target: url });
}

async function openInBrowser() {
  if (!window.__TAURI_INTERNALS__) return;
  const { invoke } = await import('@tauri-apps/api/core');
  await invoke('open_external', { target: `${SITE}/map` });
}
</script>

<template>
  <section class="map">
    <iframe
      ref="frameEl"
      class="map-frame"
      :src="MAP_URL"
      title="Карта сервера"
      allow="fullscreen"
      referrerpolicy="no-referrer"
      @load="loaded = true"
    ></iframe>
    <Transition name="map-loading">
      <div v-if="!loaded" class="map-loading"><span class="map-spinner"></span>Загружаю карту</div>
    </Transition>

    <Transition name="tools">
      <div v-if="ready" ref="toolsEl" class="map-tools">
        <button class="tool" :disabled="!meOnline" :title="!me ? 'Войдите в аккаунт' : !meOnline ? 'Вас сейчас нет на сервере' : 'Показать меня на карте'" @click="findMe">
          Найти меня
        </button>
        <button class="tool" :class="{ on: following }" :aria-pressed="following" :disabled="!meOnline && !following" title="Камера едет за вами, пока вы в игре" @click="toggleFollow">
          Следить
        </button>
        <button class="tool" title="Скопировать ссылку на это место" @click="share">Поделиться</button>
        <button class="tool" :class="{ on: claimsOpen }" :aria-expanded="claimsOpen" @click="toggleClaims">Территории</button>

        <Transition name="pop">
          <div v-if="claimsOpen" class="claims" role="menu">
            <template v-if="me">
              <p v-if="claimsLoading" class="claims-note">Загружаю</p>
              <p v-else-if="claimsError" class="claims-note">{{ claimsError }}</p>
              <p v-else-if="claims && claims.length === 0" class="claims-note">У вас пока нет территорий</p>
              <button v-for="claim in claims ?? []" :key="claim.id" class="claim" role="menuitem" @click="flyToClaim(claim)">
                <span class="claim-name">{{ claim.name }}</span>
                <span class="claim-kind">{{ KINDS[claim.kind] ?? claim.kind }}</span>
              </button>
            </template>
            <button class="claim claim-new" role="menuitem" @click="createInBrowser">
              <span class="claim-name">Создать территорию в браузере</span>
            </button>
          </div>
        </Transition>
      </div>
    </Transition>

    <!-- the mouse is held by the map: the way out is the key the player may not know (the page says when it is held) -->
    <Transition name="hint">
      <div v-if="ready && state.locked" class="map-hint">Esc отпускает курсор</div>
    </Transition>

    <button class="map-open" @click="openInBrowser">Открыть в браузере</button>
  </section>
</template>

<style scoped>
.map {
  position: relative;
  border-radius: var(--radius-md);
  border: 1px solid var(--border);
  background: var(--card);
  overflow: hidden;
}
.map-frame {
  width: 100%;
  height: 100%;
  border: 0;
  display: block;
  background: transparent;
}
.map-loading {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 10px;
  font-size: 13.5px;
  color: var(--text-muted);
  background: var(--surface);
}
.map-spinner {
  width: 16px;
  height: 16px;
  border-radius: 50%;
  border: 2px solid var(--surface-2);
  border-top-color: var(--accent);
  animation: map-spin 0.7s linear infinite;
}
@keyframes map-spin {
  to { transform: rotate(360deg); }
}
.map-loading-leave-active {
  transition: opacity var(--d-slow) ease;
}
.map-loading-leave-to {
  opacity: 0;
}

.map-tools {
  position: absolute;
  left: 12px;
  bottom: 12px;
  display: flex;
  gap: 6px;
}
.tool,
.map-open {
  min-height: 32px;
  padding: 0 12px;
  border-radius: 8px;
  border: 1px solid var(--border);
  background: color-mix(in srgb, var(--bg) 82%, transparent);
  color: var(--text-muted);
  font-size: 12.5px;
  font-weight: 600;
  cursor: pointer;
  backdrop-filter: blur(6px);
  transition: color 0.15s ease, background 0.15s ease, border-color 0.15s ease, transform var(--d-fast) var(--ease-out);
}
.tool:hover:not(:disabled),
.map-open:hover {
  color: var(--text);
}
.tool:active:not(:disabled),
.map-open:active {
  transform: scale(0.97);
}
.tool:disabled {
  opacity: 0.5;
  cursor: default;
}
.tool.on {
  color: var(--accent);
  border-color: color-mix(in srgb, var(--accent) 55%, transparent);
  background: color-mix(in srgb, var(--accent) 14%, var(--bg));
}
.map-open {
  position: absolute;
  right: 12px;
  bottom: 12px;
}

.map-hint {
  position: absolute;
  top: 12px;
  left: 50%;
  transform: translateX(-50%);
  padding: 6px 12px;
  border-radius: 8px;
  border: 1px solid var(--border);
  background: color-mix(in srgb, var(--bg) 82%, transparent);
  color: var(--text-muted);
  font-size: 12.5px;
  font-weight: 600;
  backdrop-filter: blur(6px);
  pointer-events: none;
}

.claims {
  position: absolute;
  left: 0;
  bottom: calc(100% + 8px);
  width: 280px;
  max-height: 260px;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: 6px;
  border-radius: 10px;
  border: 1px solid var(--border);
  background: var(--surface);
  box-shadow: var(--shadow-pop);
}
.claims-note {
  margin: 0;
  padding: 8px 10px;
  font-size: 13px;
  color: var(--text-muted);
}
.claim {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 12px;
  padding: 8px 10px;
  border: 0;
  border-radius: 7px;
  background: transparent;
  color: var(--text);
  font-size: 13px;
  font-weight: 600;
  text-align: left;
  cursor: pointer;
}
.claim-new {
  margin-top: 4px;
  border-top: 1px solid var(--border);
  border-radius: 0 0 7px 7px;
  padding-top: 10px;
  color: var(--text-muted);
}
.claim:hover {
  background: var(--surface-hover);
}
.claim-name {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.claim-kind {
  flex-shrink: 0;
  font-size: 12px;
  font-weight: 500;
  color: var(--text-faint);
}

/* only the opacity: the hint is centred by its own transform */
.hint-enter-active,
.hint-leave-active {
  transition: opacity var(--d-base) ease;
}
.hint-enter-from,
.hint-leave-to {
  opacity: 0;
}
.tools-enter-active,
.pop-enter-active {
  transition: opacity var(--d-base) ease, transform var(--d-base) var(--ease-out);
}
.pop-leave-active {
  transition: opacity var(--d-fast) ease;
}
.tools-enter-from,
.pop-enter-from {
  opacity: 0;
  transform: translateY(6px);
}
.pop-leave-to {
  opacity: 0;
}
@media (prefers-reduced-motion: reduce) {
  .map-spinner {
    animation-duration: 2.4s;
  }
}
</style>
