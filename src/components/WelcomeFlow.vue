<script setup>
import { computed, nextTick, onUnmounted, ref, watch } from 'vue';
import { nextPhoto, photo } from '../store/photos.js';
import { accountStore } from '../store/account.js';
import { updateState } from '../store/update.js';
import { confirmDialogState } from '../store/confirmDialog.js';
import { useLogin } from '../composables/useLogin.js';
import { useFocusTrap } from '../composables/useFocusTrap.js';
import WindowControls from './WindowControls.vue';
import MacTrafficLights from './MacTrafficLights.vue';
import { isMac } from '../utils/platform.js';
import logo from '../assets/logo.png';
import SkinFace from './SkinFace.vue';

const { authError, loggingInProvider, postLoginWelcome, loginMicrosoft, loginElyBy, cancelLogin } = useLogin();
const emit = defineEmits(['update:maximized', 'closing']);
const welcomePanel = ref(null);
const windowControls = ref(null);
const isMaximized = ref(false);
const isClosing = ref(false);
const welcomeVisible = computed(() => accountStore.checking || (!accountStore.loggedIn && !accountStore.guest) || postLoginWelcome.value);
// the greeting after a sign-in closes by itself
const GREETING_MS = 1800;
let greetingTimer = null;
watch(
  () => postLoginWelcome.value && accountStore.loggedIn,
  (greeting) => {
    clearTimeout(greetingTimer);
    if (greeting) greetingTimer = setTimeout(() => (postLoginWelcome.value = false), GREETING_MS);
  },
  { immediate: true },
);
// the interval equals the length of the drift animation
let photoTimer = null;
watch(
  welcomeVisible,
  (visible) => {
    clearInterval(photoTimer);
    if (visible) photoTimer = setInterval(() => !document.hidden && nextPhoto(), 30000);
  },
  { immediate: true },
);
// some sign-in errors are in English with a server's answer inside
const errorText = computed(() => (/[а-яё]/i.test(authError.value ?? '') ? authError.value : authError.value && 'Не удалось войти, попробуйте ещё раз'));
// the buttons change with the state, the focus follows after the transition
watch([() => accountStore.checking, loggingInProvider], () => {
  nextTick(() => setTimeout(() => welcomePanel.value?.querySelector('.welcome-provider, .login-cancel')?.focus(), 250));
});

// a window over this screen (update, confirmation) holds the focus itself
useFocusTrap(welcomePanel, () => welcomeVisible.value && !accountStore.checking && !updateState.available && !confirmDialogState.open, '.welcome-provider, .login-cancel, .login-links button');

function onKeydown(event) {
  if (event.key === 'Escape' && loggingInProvider.value) cancelLogin();
}

function onWindowClosing() {
  isClosing.value = true;
  emit('closing');
}

function onMaximized(value) {
  isMaximized.value = value;
  emit('update:maximized', value);
}

window.addEventListener('keydown', onKeydown);
onUnmounted(() => {
  window.removeEventListener('keydown', onKeydown);
  clearTimeout(greetingTimer);
  clearInterval(photoTimer);
});

async function openExternal(target) {
  if (!window.__TAURI_INTERNALS__) return;
  const { invoke } = await import('@tauri-apps/api/core');
  await invoke('open_external', { target });
}
</script>

<template>
  <Transition name="welcome-page">
    <div v-if="welcomeVisible" class="welcome-screen" :class="{ closing: isClosing }">
      <Transition name="photo">
        <div :key="photo.src" class="welcome-photo" :style="{ backgroundImage: `url('${photo.src}')` }" aria-hidden="true"></div>
      </Transition>
      <div class="welcome-shade" aria-hidden="true"></div>

      <div class="welcome-chrome">
        <WindowControls
          ref="windowControls"
          guard-mods
          @update:maximized="onMaximized"
          @closing="onWindowClosing"
        />
        <div v-if="isMac" class="welcome-mac-lights">
          <MacTrafficLights
            :maximized="isMaximized"
            @close="windowControls?.close()"
            @minimize="windowControls?.minimize()"
            @maximize="windowControls?.toggleMaximize()"
          />
        </div>
      </div>

      <main class="welcome-story">
        <p v-if="photo.author" class="welcome-caption">Автор фотографии: {{ photo.author }}</p>
      </main>

      <aside ref="welcomePanel" class="welcome-login-panel" aria-labelledby="welcome-login-title">
        <header class="welcome-brand">
          <img :src="logo" alt="" />
          <span>Lemi<b>Craft</b></span>
        </header>

        <div class="welcome-panel-content">
          <Transition name="login-stage" mode="out-in">
            <div v-if="accountStore.checking" key="checking" class="welcome-checking">
            <span class="welcome-spinner" aria-hidden="true"></span>
            <h2>Проверяем аккаунт</h2>
            <p>Это займёт всего пару секунд</p>
            </div>

          <section v-else-if="postLoginWelcome && accountStore.loggedIn" key="login-success" class="login-success" role="status">
            <SkinFace v-if="accountStore.skinUrl" class="success-face" :url="accountStore.skinUrl" :size="88" :radius="24" />
            <div v-else class="success-face success-face-fallback" aria-hidden="true">{{ accountStore.username?.charAt(0)?.toUpperCase() || '?' }}</div>
            <h2 id="welcome-login-title">С возвращением,<br /><span>{{ accountStore.username }}!</span></h2>
          </section>

          <section v-else-if="loggingInProvider" key="authenticating" class="login-wait" role="status" aria-live="polite">
            <div class="provider-mark" aria-hidden="true">
              <svg v-if="loggingInProvider === 'microsoft'" class="microsoft-logo" viewBox="0 0 24 24">
                <path fill="#f25022" d="M1 1h10v10H1z" /><path fill="#7fba00" d="M13 1h10v10H13z" />
                <path fill="#00a4ef" d="M1 13h10v10H1z" /><path fill="#ffb900" d="M13 13h10v10H13z" />
              </svg>
              <img v-else src="../assets/elyby-favicon.ico" alt="" />
            </div>
            <h2 id="welcome-login-title">Продолжите вход</h2>
            <p class="login-instructions">
              {{ loggingInProvider === 'elyby'
                ? 'Завершите вход в открывшемся браузере'
                : 'Завершите вход в открывшемся окне' }}
            </p>
            <span class="welcome-spinner" aria-hidden="true"></span>
            <button class="login-cancel" @click="cancelLogin">Отменить вход</button>
          </section>

          <div v-else key="providers" class="login-options">
            <div class="panel-heading">
              <h2 id="welcome-login-title">Войти в аккаунт</h2>
              <p>Выберите аккаунт для игры</p>
            </div>

            <div class="welcome-providers">
              <button class="welcome-provider" @click="loginMicrosoft">
                <svg class="microsoft-logo" viewBox="0 0 24 24" aria-hidden="true">
                  <path fill="#f25022" d="M1 1h10v10H1z" /><path fill="#7fba00" d="M13 1h10v10H13z" />
                  <path fill="#00a4ef" d="M1 13h10v10H1z" /><path fill="#ffb900" d="M13 13h10v10H13z" />
                </svg>
                <span>Продолжить с Microsoft</span>
                <svg class="provider-arrow" viewBox="0 0 24 24" aria-hidden="true"><path d="m9 18 6-6-6-6" /></svg>
              </button>
              <button class="welcome-provider" @click="loginElyBy">
                <img class="elyby-logo" src="../assets/elyby-favicon.ico" alt="" />
                <span>Продолжить с Ely.by</span>
                <svg class="provider-arrow" viewBox="0 0 24 24" aria-hidden="true"><path d="m9 18 6-6-6-6" /></svg>
              </button>
            </div>

            <p v-if="authError" class="welcome-error" role="alert">{{ errorText }}</p>
            <button class="guest-enter" @click="accountStore.guest = true">Продолжить без входа</button>
            <div class="login-links">
              <span>Впервые здесь?</span>
              <button @click="openExternal('https://lemicraft.ru/how-to-play')">Как начать играть</button>
            </div>
          </div>
          </Transition>
        </div>
      </aside>
    </div>
  </Transition>
</template>

<style scoped>
.welcome-screen {
  position: absolute;
  inset: 0;
  z-index: 150; /* over the sidebar, under the dialogs and toasts */
  display: flex;
  overflow: hidden;
  color: var(--text);
  background-color: var(--bg);
}
.welcome-photo {
  position: absolute;
  /* beside the panel, not under it: the middle of the picture stays in view */
  inset: 0 clamp(320px, 25%, 460px) 0 0;
  background-position: center;
  background-size: cover;
  animation: welcome-drift 30s ease-out both;
}
@keyframes welcome-drift {
  from { transform: scale(1); }
  to { transform: scale(1.06) translateX(-1.2%); }
}
.photo-enter-active, .photo-leave-active { transition: opacity 1.2s ease; }
.photo-enter-from, .photo-leave-to { opacity: 0; }
.welcome-shade {
  position: absolute;
  inset: 0;
  background: linear-gradient(0deg, rgba(0, 0, 0, .4), transparent 30%), linear-gradient(90deg, rgba(7, 6, 8, .18), rgba(7, 6, 8, .42));
  pointer-events: none;
}
.welcome-chrome { position: absolute; inset: 0 0 auto; z-index: 20; }
.welcome-mac-lights { position: absolute; top: 14px; left: 18px; z-index: 22; -webkit-app-region: no-drag; }
.welcome-story {
  position: relative;
  z-index: 2;
  display: flex;
  flex: 1 1 auto;
  min-width: 0;
  flex-direction: column;
  justify-content: space-between;
  padding: 58px clamp(30px, 6vw, 92px) 32px;
  -webkit-app-region: drag;
}
.welcome-brand { display: flex; flex: none; flex-direction: column; align-items: center; gap: 12px; margin: 0; font-family: var(--font-display); font-size: 21px; font-weight: 600; text-shadow: 0 2px 16px rgba(0, 0, 0, .36); animation: brand-appear var(--d-slow) var(--ease-out) both; }
.welcome-brand img { width: 66px; height: 66px; border-radius: 19px; object-fit: cover; box-shadow: 0 10px 30px rgba(0, 0, 0, .34); }
.welcome-brand b { font-weight: 700; }
.welcome-caption { position: absolute; bottom: 14px; left: 18px; margin: 0; color: rgba(255, 255, 255, .64); font-size: 11px; text-shadow: 0 1px 8px rgba(0, 0, 0, .4); }
.welcome-login-panel {
  position: relative;
  z-index: 3;
  display: flex;
  flex: 0 0 25%;
  min-width: 320px;
  max-width: 460px;
  flex-direction: column;
  justify-content: flex-start;
  padding: clamp(72px, 14vh, 150px) clamp(24px, 2.3vw, 38px) 32px;
  border-left: 1px solid rgba(255, 255, 255, .08);
  background: rgba(20, 18, 22, .98);
  box-shadow: -28px 0 70px rgba(0, 0, 0, .3);
  -webkit-app-region: no-drag;
  animation: panel-appear var(--d-slow) var(--ease-out) both;
}
.welcome-panel-content { display: flex; flex: 1; min-height: 0; flex-direction: column; justify-content: flex-start; margin-top: 40px; }
.login-options { width: 100%; animation: content-appear var(--d-slow) var(--ease-out) both; }
.panel-heading { text-align: center; }
.login-success { display: flex; flex-direction: column; align-items: center; width: 100%; margin: auto 0; text-align: center; animation: content-appear .35s ease both; }
.success-face { margin-bottom: 22px; animation: face-appear .55s cubic-bezier(.2,.8,.2,1) both; }
.success-face-fallback { display: grid; width: 88px; height: 88px; margin-bottom: 22px; place-items: center; border: 1px solid var(--border); border-radius: 24px; background: var(--surface-2); color: var(--text); font-family: var(--font-display); font-size: 32px; font-weight: 800; box-shadow: 0 8px 24px rgba(0, 0, 0, .25); }
.login-success h2 { margin: 0; font-size: 23px; font-weight: 600; line-height: 1.24; letter-spacing: -.01em; overflow-wrap: anywhere; }
.login-success h2 span { color: var(--accent); }
@keyframes face-appear { from { opacity: 0; transform: translateY(8px) scale(.88); } to { opacity: 1; transform: translateY(0) scale(1); } }
.login-success h2 { animation: content-appear var(--d-slow) var(--ease-out) .12s both; }
.login-wait { display: flex; flex-direction: column; align-items: center; width: 100%; text-align: center; animation: content-appear var(--d-slow) var(--ease-out) both; }
.provider-mark { display: grid; width: 62px; height: 62px; margin-bottom: 22px; place-items: center; border: 1px solid var(--border); border-radius: 18px; background: var(--surface-2); box-shadow: 0 8px 24px rgba(0, 0, 0, .2); }
.provider-mark img, .provider-mark .microsoft-logo { width: 30px; height: 30px; }
.login-wait h2 { margin: 0; font-size: 23px; font-weight: 600; letter-spacing: -.01em; }
.login-instructions { max-width: 270px; margin: 9px 0 0; color: var(--text-muted); font-size: 13px; line-height: 1.55; }
.login-wait .welcome-spinner { margin: 24px 0 0; }
.login-cancel { margin-top: 22px; padding: 9px 22px; border: 1px solid var(--border); border-radius: var(--radius-sm); background: var(--surface-2); color: var(--text); font-size: 13px; cursor: pointer; transition: background var(--d-fast); }
.login-cancel:hover { background: var(--surface-hover); }
.panel-heading h2, .welcome-checking h2 { margin: 0; font-size: 24px; font-weight: 600; letter-spacing: -.01em; }
.panel-heading > p:last-child, .welcome-checking p { margin: 8px 0 0; color: var(--text-muted); font-size: 13px; line-height: 1.5; }
.welcome-providers { display: grid; gap: 10px; margin-top: 26px; }
.welcome-provider { display: flex; align-items: center; gap: 12px; width: 100%; min-height: 50px; padding: 0 14px; border: 1px solid var(--border); border-radius: var(--radius-sm); background: var(--surface-2); color: var(--text); font-size: 14px; font-weight: 600; text-align: left; cursor: pointer; transition: border-color var(--d-fast), background var(--d-fast), transform var(--d-fast); }
.welcome-provider:hover:not(:disabled) { border-color: var(--text-faint); background: var(--surface-hover); }
.welcome-provider:active:not(:disabled) { transform: scale(.985); }
.welcome-provider:disabled { opacity: .55; cursor: wait; }
.microsoft-logo, .elyby-logo { width: 19px; height: 19px; flex: none; }
.elyby-logo { width: 22px; height: 22px; border-radius: 6px; object-fit: contain; image-rendering: pixelated; }
.provider-arrow { width: 16px; height: 16px; margin-left: auto; fill: none; stroke: var(--text-faint); stroke-width: 1.8; stroke-linecap: round; stroke-linejoin: round; }
.welcome-error { margin: 14px 0 0; padding: 10px 12px; border: 1px solid rgba(239, 68, 68, .35); border-radius: var(--radius-sm); background: var(--bad-soft); color: var(--text); text-align: center; font-size: 13px; line-height: 1.5; overflow-wrap: anywhere; }
.guest-enter { display: block; margin: 16px auto 0; padding: 8px 14px; border: 0; border-radius: var(--radius-sm); background: transparent; color: var(--text-muted); font-size: 13px; font-weight: 600; cursor: pointer; transition: color var(--d-fast), background-color var(--d-fast); }
.guest-enter:hover { background: var(--surface-hover); color: var(--text); }
.login-links { display: flex; flex-wrap: wrap; align-items: baseline; justify-content: center; gap: 4px 8px; margin-top: 26px; color: var(--text-muted); font-size: 13px; }
.login-links button { padding: 2px 0; border: 0; background: transparent; color: var(--text); font-size: 13px; text-decoration: underline; text-underline-offset: 3px; cursor: pointer; transition: color var(--d-fast); }
.login-links button:hover { color: var(--accent); }
.welcome-checking { display: grid; margin: auto 0; justify-items: center; text-align: center; }
.welcome-spinner { width: 32px; height: 32px; margin-bottom: 17px; border: 3px solid var(--border); border-top-color: var(--accent); border-radius: 50%; animation: checking-spin .8s linear infinite; }
@keyframes checking-spin { to { transform: rotate(360deg); } }
@keyframes brand-appear { from { opacity: 0; transform: translateY(10px) scale(.96); } to { opacity: 1; transform: translateY(0) scale(1); } }
@keyframes panel-appear { from { opacity: 0; transform: translateX(24px); } to { opacity: 1; transform: translateX(0); } }
@keyframes content-appear { from { opacity: 0; transform: translateY(8px); } to { opacity: 1; transform: translateY(0); } }
.login-stage-enter-active, .login-stage-leave-active { transition: opacity .18s ease, transform .18s ease; }
.login-stage-enter-from { opacity: 0; transform: translateY(8px); }
.login-stage-leave-to { opacity: 0; transform: translateY(-8px); }
.welcome-page-enter-active, .welcome-page-leave-active { transition: opacity var(--d-slow) ease; }
.welcome-page-enter-from, .welcome-page-leave-to { opacity: 0; }
.closing { animation: welcome-close .18s ease forwards; }
@keyframes welcome-close { to { opacity: 0; } }
@media (prefers-reduced-motion: reduce) {
  .welcome-page-enter-active, .welcome-page-leave-active, .login-stage-enter-active, .login-stage-leave-active { transition-duration: 0ms; }
  .welcome-spinner { animation-duration: 2.4s; }
  .welcome-photo, .welcome-brand, .welcome-login-panel, .login-options, .login-success h2, .success-face, .login-wait { animation: none; }
}
</style>
