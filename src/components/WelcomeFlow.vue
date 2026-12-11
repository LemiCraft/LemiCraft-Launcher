<script setup>
import { computed, onUnmounted, ref } from 'vue';
import { accountStore } from '../store/account.js';
import { useLogin } from '../composables/useLogin.js';
import { useFocusTrap } from '../composables/useFocusTrap.js';
import SkinFace from './SkinFace.vue';
import WindowControls from './WindowControls.vue';
import MacTrafficLights from './MacTrafficLights.vue';
import { isMac } from '../utils/platform.js';
import helloBackground from '../assets/hello1.png';
import logo from '../assets/logo.png';

const { authError, loggingInProvider, postLoginWelcome, loginMicrosoft, loginElyBy, cancelLogin } = useLogin();
const emit = defineEmits(['update:maximized', 'closing']);
const welcomePanel = ref(null);
const windowControls = ref(null);
const isMaximized = ref(false);
const isClosing = ref(false);
const welcomeVisible = computed(() => accountStore.checking || !accountStore.loggedIn || postLoginWelcome.value);

useFocusTrap(welcomePanel, () => welcomeVisible.value && !accountStore.checking, '.welcome-provider, .login-cancel, .welcome-pass, .welcome-start');

const imageStyle = {
  '--welcome-image': `url("${helloBackground}")`,
};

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
onUnmounted(() => window.removeEventListener('keydown', onKeydown));

async function openExternal(target) {
  if (!window.__TAURI_INTERNALS__) return;
  const { invoke } = await import('@tauri-apps/api/core');
  await invoke('open_external', { target });
}
</script>

<template>
  <Transition name="welcome-page">
    <div v-if="welcomeVisible" class="welcome-screen" :class="{ closing: isClosing }" :style="imageStyle">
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
        <div class="welcome-message">
        </div>
        <p class="welcome-caption">Автор фотографии: LlishHo</p>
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

          <section v-else-if="postLoginWelcome && accountStore.loggedIn" key="login-success" class="login-success" aria-labelledby="welcome-login-title">
            <SkinFace v-if="accountStore.skinUrl" class="success-face" :url="accountStore.skinUrl" :size="88" :radius="24" />
            <div v-else class="success-face-fallback" aria-hidden="true">{{ accountStore.username?.charAt(0)?.toUpperCase() || '?' }}</div>
            <h2 id="welcome-login-title">С возвращением,<br /><span>{{ accountStore.username }}!</span></h2>
            <button class="welcome-start" @click="postLoginWelcome = false">Начать</button>
          </section>

          <section v-else-if="loggingInProvider" key="authenticating" class="login-wait" role="status" aria-live="polite">
            <div class="provider-mark" aria-hidden="true">
              <svg v-if="loggingInProvider === 'microsoft'" class="microsoft-logo" viewBox="0 0 24 24">
                <path fill="#f25022" d="M1 1h10v10H1z" /><path fill="#7fba00" d="M13 1h10v10H13z" />
                <path fill="#00a4ef" d="M1 13h10v10H1z" /><path fill="#ffb900" d="M13 13h10v10H13z" />
              </svg>
              <img v-else src="../assets/elyby-favicon.ico" alt="" />
            </div>
            <h2 id="welcome-login-title">Продолжи вход</h2>
            <p class="login-instructions">
              {{ loggingInProvider === 'elyby'
                ? 'Заверши авторизацию на странице Ely.by в открывшемся браузере.'
                : 'Заверши авторизацию в открывшемся окне Microsoft.' }}
            </p>
            <div class="login-progress" aria-hidden="true"><span class="progress-dot"></span><span>Ожидаем подтверждения</span></div>
            <button class="login-cancel" @click="cancelLogin">Отменить вход</button>
          </section>

          <div v-else key="providers" class="login-options">
            <div class="panel-heading">
              <h2 id="welcome-login-title">Войти в лаунчер</h2>
              <p>Выбери аккаунт, с которым будешь играть.</p>
            </div>

            <div class="welcome-providers">
              <button class="welcome-provider" @click="loginMicrosoft">
                <svg class="microsoft-logo" viewBox="0 0 24 24" aria-hidden="true">
                  <path fill="#f25022" d="M1 1h10v10H1z" /><path fill="#7fba00" d="M13 1h10v10H13z" />
                  <path fill="#00a4ef" d="M1 13h10v10H1z" /><path fill="#ffb900" d="M13 13h10v10H13z" />
                </svg>
                <span>Продолжить с Microsoft</span>
                <span class="provider-arrow" aria-hidden="true">›</span>
              </button>
              <button class="welcome-provider" @click="loginElyBy">
                <img class="elyby-logo" src="../assets/elyby-favicon.ico" alt="" />
                <span>Продолжить с Ely.by</span>
                <span class="provider-arrow" aria-hidden="true">›</span>
              </button>
            </div>

            <p v-if="authError" class="welcome-error" role="alert">{{ authError }}</p>
            <div class="welcome-divider"><span>или</span></div>
            <button class="welcome-pass" @click="openExternal('https://lemicraft.ru/how-to-play')">
              <span>Купить проходку</span><span aria-hidden="true">↗</span>
            </button>
            <p class="welcome-pass-hint">Уже есть аккаунт? Выбери его выше, чтобы войти.</p>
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
  z-index: 500;
  display: flex;
  overflow: hidden;
  color: var(--text);
  background-color: var(--bg);
  background-image: var(--welcome-image);
  background-position: center;
  background-repeat: no-repeat;
  background-size: cover;
}
.welcome-shade {
  position: absolute;
  inset: 0;
  background: rgba(7, 6, 8, .48);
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
.welcome-brand { display: flex; flex: none; flex-direction: column; align-items: center; gap: 12px; margin: 0; font-family: var(--font-display); font-size: 21px; font-weight: 600; text-shadow: 0 2px 16px rgba(0, 0, 0, .36); animation: brand-appear .65s cubic-bezier(.2,.8,.2,1) both; }
.welcome-brand img { width: 66px; height: 66px; border-radius: 19px; object-fit: cover; box-shadow: 0 10px 30px rgba(0, 0, 0, .34); }
.welcome-brand b { font-weight: 850; }
.welcome-message { width: min(590px, 90%); margin-top: auto; margin-bottom: auto; padding-top: 50px; text-shadow: 0 2px 24px rgba(0, 0, 0, .55); }
.welcome-eyebrow, .panel-eyebrow { margin: 0 0 12px; color: #ffb1a5; font-size: 10px; font-weight: 800; letter-spacing: .16em; }
.welcome-message h1 { font-size: clamp(36px, 4.4vw, 64px); font-weight: 850; line-height: 1.05; letter-spacing: -.04em; }
.welcome-description { max-width: 430px; margin-top: 17px; color: rgba(255, 255, 255, .82); font-size: 15px; line-height: 1.65; }
.welcome-features { display: flex; align-items: center; gap: 12px; margin-top: 24px; color: rgba(255, 255, 255, .9); font-size: 12px; font-weight: 650; }
.welcome-features i { width: 4px; height: 4px; border-radius: 50%; background: var(--accent); box-shadow: 0 0 10px var(--accent); }
.welcome-caption { margin: 0; color: rgba(255, 255, 255, .64); font-size: 11px; text-shadow: 0 1px 8px rgba(0, 0, 0, .4); }
.welcome-login-panel {
  position: relative;
  z-index: 3;
  display: flex;
  flex: 0 0 25%;
  min-width: 320px;
  max-width: 460px;
  flex-direction: column;
  justify-content: flex-start;
  padding: 108px clamp(24px, 2.3vw, 38px) 32px;
  border-left: 1px solid rgba(255, 255, 255, .08);
  background: rgba(20, 18, 22, .98);
  box-shadow: -28px 0 70px rgba(0, 0, 0, .3);
  -webkit-app-region: no-drag;
  animation: panel-appear .55s cubic-bezier(.2,.8,.2,1) both;
}
.welcome-panel-content { display: flex; flex: 1; min-height: 0; flex-direction: column; justify-content: center; }
.login-options { width: 100%; margin: auto 0; animation: content-appear .3s ease both; }
.panel-heading { text-align: center; }
.login-success { display: flex; flex-direction: column; align-items: center; width: 100%; margin: auto 0; text-align: center; animation: content-appear .35s ease both; }
.success-face { margin-bottom: 22px; animation: face-appear .55s cubic-bezier(.2,.8,.2,1) both; }
.success-face-fallback { display: grid; width: 88px; height: 88px; margin-bottom: 22px; place-items: center; border: 1px solid var(--border); border-radius: 24px; background: var(--surface-2); color: var(--text); font-family: var(--font-display); font-size: 32px; font-weight: 800; box-shadow: 0 8px 24px rgba(0, 0, 0, .25); }
.login-success .panel-eyebrow { margin-bottom: 8px; }
.login-success h2 { margin: 0; font-size: 23px; font-weight: 800; line-height: 1.24; letter-spacing: -.025em; overflow-wrap: anywhere; }
.login-success h2 span { color: var(--accent); }
.success-caption { margin: 9px 0 0; color: var(--text-muted); font-size: 12px; line-height: 1.5; }
.welcome-start { width: 100%; min-height: 48px; margin-top: 25px; border: 0; border-radius: var(--radius-sm); background: var(--accent); color: #fff; font-size: 13px; font-weight: 800; cursor: pointer; box-shadow: 0 8px 24px rgba(255, 95, 95, .22); transition: transform var(--d-fast), filter var(--d-fast), box-shadow var(--d-fast); }
.welcome-start:hover { filter: brightness(1.08); transform: translateY(-1px); box-shadow: 0 11px 28px rgba(255, 95, 95, .3); }
.welcome-start:active { transform: scale(.985); }
.login-wait { display: flex; flex-direction: column; align-items: center; width: 100%; margin: auto 0; text-align: center; animation: content-appear .3s ease both; }
.provider-mark { display: grid; width: 62px; height: 62px; margin-bottom: 22px; place-items: center; border: 1px solid var(--border); border-radius: 18px; background: var(--surface-2); box-shadow: 0 8px 24px rgba(0, 0, 0, .2); }
.provider-mark img, .provider-mark .microsoft-logo { width: 30px; height: 30px; }
.login-wait .panel-eyebrow { margin-bottom: 8px; }
.login-wait h2 { margin: 0; font-size: 23px; font-weight: 800; letter-spacing: -.025em; }
.login-instructions { max-width: 270px; margin: 9px 0 0; color: var(--text-muted); font-size: 12px; line-height: 1.55; }
.login-progress { display: flex; align-items: center; gap: 10px; width: 100%; margin-top: 22px; padding: 13px; border: 1px solid var(--border); border-radius: var(--radius-sm); background: rgba(255, 255, 255, .03); color: var(--text-muted); font-size: 11px; }
.login-cancel { margin-top: 16px; padding: 8px 12px; border: 0; background: transparent; color: var(--text-faint); font-size: 11px; cursor: pointer; transition: color var(--d-fast); }
.login-cancel:hover { color: var(--text); }
.panel-heading h2, .welcome-checking h2 { margin: 0; font-size: 24px; font-weight: 800; letter-spacing: -.025em; }
.panel-heading > p:last-child, .welcome-checking p { margin: 8px 0 0; color: var(--text-muted); font-size: 12px; line-height: 1.5; }
.panel-eyebrow { margin-bottom: 9px; color: var(--accent); font-size: 9px; }
.welcome-providers { display: grid; gap: 10px; margin-top: 26px; }
.welcome-provider { display: flex; align-items: center; gap: 12px; width: 100%; min-height: 50px; padding: 0 14px; border: 1px solid var(--border); border-radius: var(--radius-sm); background: var(--surface-2); color: var(--text); font-size: 12px; font-weight: 650; text-align: left; cursor: pointer; transition: border-color var(--d-fast), background var(--d-fast), transform var(--d-fast); }
.welcome-provider:hover:not(:disabled) { border-color: var(--accent); background: var(--surface-hover); }
.welcome-provider:active:not(:disabled) { transform: scale(.985); }
.welcome-provider:disabled { opacity: .55; cursor: wait; }
.microsoft-logo, .elyby-logo { width: 19px; height: 19px; flex: none; }
.elyby-logo { object-fit: contain; }
.provider-arrow { margin-left: auto; color: var(--text-muted); font-size: 21px; }
.welcome-divider { display: flex; align-items: center; gap: 12px; margin: 23px 0 16px; color: var(--text-faint); font-size: 10px; }
.welcome-divider::before, .welcome-divider::after { height: 1px; flex: 1; background: var(--border); content: ''; }
.welcome-pass { display: flex; align-items: center; justify-content: space-between; width: 100%; min-height: 46px; padding: 0 14px; border: 1px solid rgba(255, 95, 95, .36); border-radius: var(--radius-sm); background: var(--accent-soft); color: #ffaaa0; font-size: 12px; font-weight: 750; cursor: pointer; transition: border-color var(--d-fast), background var(--d-fast), color var(--d-fast); }
.welcome-pass:hover { border-color: var(--accent); background: rgba(255, 95, 95, .22); color: var(--text); }
.welcome-pass-hint { margin: 14px 0 0; color: var(--text-faint); font-size: 10px; line-height: 1.5; text-align: center; }
.welcome-error { margin: 12px 0 0; color: var(--bad); font-size: 11px; line-height: 1.5; }
.progress-dot { width: 7px; height: 7px; border-radius: 50%; background: var(--accent); box-shadow: 0 0 10px var(--accent); animation: progress-pulse 1.15s ease-in-out infinite; }
.welcome-checking { display: grid; margin: auto 0; justify-items: center; text-align: center; }
.welcome-spinner { width: 32px; height: 32px; margin-bottom: 17px; border: 3px solid var(--border); border-top-color: var(--accent); border-radius: 50%; animation: checking-spin .8s linear infinite; }
@keyframes checking-spin { to { transform: rotate(360deg); } }
@keyframes progress-pulse { 50% { opacity: .35; transform: scale(.78); } }
@keyframes brand-appear { from { opacity: 0; transform: translateY(10px) scale(.96); } to { opacity: 1; transform: translateY(0) scale(1); } }
@keyframes panel-appear { from { opacity: 0; transform: translateX(24px); } to { opacity: 1; transform: translateX(0); } }
@keyframes content-appear { from { opacity: 0; transform: translateY(8px); } to { opacity: 1; transform: translateY(0); } }
@keyframes face-appear { from { opacity: 0; transform: translateY(8px) scale(.88); } to { opacity: 1; transform: translateY(0) scale(1); } }
.login-stage-enter-active, .login-stage-leave-active { transition: opacity .18s ease, transform .18s ease; }
.login-stage-enter-from { opacity: 0; transform: translateY(8px); }
.login-stage-leave-to { opacity: 0; transform: translateY(-8px); }
.welcome-page-enter-active, .welcome-page-leave-active { transition: opacity var(--d-slow) ease; }
.welcome-page-enter-from, .welcome-page-leave-to { opacity: 0; }
.closing { animation: welcome-close .18s ease forwards; }
@keyframes welcome-close { to { opacity: 0; } }
@media (max-width: 920px) {
  .welcome-login-panel { flex-basis: 34%; min-width: 300px; }
  .welcome-story { padding-left: 34px; padding-right: 28px; }
}
@media (max-width: 680px) {
  .welcome-screen { flex-direction: column; overflow-y: auto; }
  .welcome-story { min-height: 42vh; flex: 1 0 auto; padding: 54px 26px 20px; }
  .welcome-message { width: 100%; padding-top: 26px; }
  .welcome-message h1 { font-size: clamp(32px, 9vw, 44px); }
  .welcome-description { max-width: 430px; font-size: 13px; }
  .welcome-caption { display: none; }
  .welcome-login-panel { flex: 0 0 auto; width: 100%; max-width: none; min-width: 0; padding: 96px 26px 26px; border-top: 1px solid rgba(255, 255, 255, .08); border-left: 0; }
  .welcome-panel-content { flex: initial; margin-top: 30px; }
}
@media (prefers-reduced-motion: reduce) {
  .welcome-page-enter-active, .welcome-page-leave-active, .login-stage-enter-active, .login-stage-leave-active { transition-duration: 0ms; }
  .progress-dot, .welcome-spinner { animation-duration: 2.4s; }
  .welcome-brand, .welcome-login-panel, .login-options, .login-wait, .login-success, .success-face { animation: none; }
}
</style>
