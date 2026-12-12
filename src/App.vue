<script setup>
import { onMounted, ref, watch } from 'vue';
import WindowControls from './components/WindowControls.vue';
import AppSidebar from './components/AppSidebar.vue';
import HomeView from './components/HomeView.vue';
import SkinsView from './components/SkinsView.vue';
import ModsView from './components/ModsView.vue';
import MapView from './components/MapView.vue';
import LogsView from './components/LogsView.vue';
import SettingsView from './components/SettingsView.vue';
import RulesView from './components/RulesView.vue';
import ProfileView from './components/ProfileView.vue';
import ProgressToast from './components/ProgressToast.vue';
import NotificationStack from './components/NotificationStack.vue';
import UpdateModal from './components/UpdateModal.vue';
import ConfirmDialog from './components/ConfirmDialog.vue';
import { accountStore, refreshAccount } from './store/account.js';
import { clearProfile, profileView } from './store/profile.js';
import { startInstallListeners } from './store/installProgress.js';
import { skinsState, startElybyLoginListeners } from './store/skins.js';
import { checkForUpdate } from './store/update.js';
import { modsState, startModsProgressListener, startDeepLinkListener } from './store/mods.js';
import { startViolationsWatcher } from './store/violations.js';
import { startNotifyWatcher } from './store/notifyWatch.js';
import { navRequest } from './store/navigate.js';
import TourOverlay from './components/TourOverlay.vue';
import { startTourAfterWelcome, startTourOnFirstRun } from './store/tour.js';
import WelcomeFlow from './components/WelcomeFlow.vue';
import { newsState } from './store/news.js';
import { postLoginWelcome } from './composables/useLogin.js';

const isLogsWindow = ref(false);
const windowResolved = ref(!window.__TAURI_INTERNALS__);

const active = ref('home');
const isMaximized = ref(false);
const isClosing = ref(false);
const windowControls = ref(null);

const DISCORD_PAGE_LABELS = {
  home: 'Читает новости',
  skins: 'Настраивает скин',
  mods: 'Управляет модами',
  map: 'Смотрит карту сервера',
  rules: 'Читает правила',
  settings: 'В настройках',
  profile: 'Смотрит профиль',
};

async function syncDiscordPage(page) {
  const { invoke } = await import('@tauri-apps/api/core');
  await invoke('set_discord_page', { page: DISCORD_PAGE_LABELS[page] ?? 'В лаунчере' });
}

watch(active, (page) => {
  if (!isLogsWindow.value) syncDiscordPage(page);
});

// The profile belongs to one account: a logout or another account drops it, and a guest has no profile page
// (the account finishing its own loading is not a change: the page may be showing a profile by then)
watch(
  () => [accountStore.loggedIn, accountStore.uuid, accountStore.provider],
  ([loggedIn, uuid, provider], [wasLoggedIn, wasUuid, wasProvider]) => {
    if (wasLoggedIn && (!loggedIn || uuid !== wasUuid || provider !== wasProvider)) clearProfile();
    if (!loggedIn && !accountStore.checking && active.value === 'profile' && !profileView.nick) active.value = 'home';
  },
);

// A link of the launcher (news, profile, a page) asks for its page
watch(
  () => navRequest.stamp,
  () => {
    if (navRequest.page) active.value = navRequest.page;
  },
);

// A lemicraft://import/<code> link switches to the mods page; ModsView picks up pendingImportCode itself
watch(
  () => modsState.pendingImportCode,
  (code) => {
    if (code) active.value = 'mods';
  },
);

// The window's own file drop is off, so a file let go outside a drop area would be opened by the web view
// and replace the page of the app
function keepFilesOut(event) {
  if (event.dataTransfer?.types?.includes('Files')) event.preventDefault();
}

onMounted(async () => {
  window.addEventListener('dragover', keepFilesOut);
  window.addEventListener('drop', keepFilesOut);
  if (window.__TAURI_INTERNALS__) {
    const { getCurrentWindow } = await import('@tauri-apps/api/window');
    isLogsWindow.value = getCurrentWindow().label === 'logs';
    windowResolved.value = true;
  }
  if (!isLogsWindow.value) {
    refreshAccount();
    startInstallListeners();
    startElybyLoginListeners();
    checkForUpdate();
    startModsProgressListener();
    startDeepLinkListener();
    startViolationsWatcher();
    startNotifyWatcher();
    let tourScheduled = false;
    let welcomeShownThisRun = false;
    const scheduleTour = () => {
      if (tourScheduled) return;
      tourScheduled = true;
      setTimeout(welcomeShownThisRun ? startTourAfterWelcome : startTourOnFirstRun, 1200);
    };
    watch(
      () => accountStore.checking,
      (checking) => {
        if (checking) return;
        if (!accountStore.loggedIn) {
          welcomeShownThisRun = true;
          return;
        }
        if (postLoginWelcome.value) return;
        scheduleTour();
      },
      { immediate: true },
    );
    watch(() => accountStore.loggedIn, (loggedIn) => {
      if (!loggedIn) {
        if (!accountStore.checking) welcomeShownThisRun = true;
        return;
      }
      if (postLoginWelcome.value) return;
      scheduleTour();
    });
    watch(() => accountStore.guest, (guest) => {
      if (guest) scheduleTour();
    });
    watch(postLoginWelcome, (showing, wasShowing) => {
      if (wasShowing && !showing && accountStore.loggedIn) scheduleTour();
    });
    // a click on the notification of a post: the news page, with the post open
    import('@tauri-apps/api/event').then(({ listen }) =>
      listen('open-news', (event) => {
        newsState.pendingOpenId = String(event.payload);
        active.value = 'home';
      }),
    );
    syncDiscordPage(active.value);
  }
});
</script>

<template>
  <template v-if="windowResolved">
    <div v-if="isLogsWindow" class="shell logs-shell" :class="{ closing: isClosing }">
      <WindowControls title="Логи игры" :fade-on-close="false" @update:maximized="isMaximized = $event" @closing="isClosing = true" />
      <main class="content logs-content">
        <LogsView />
      </main>
    </div>

    <div v-else class="shell" :class="{ maximized: isMaximized, closing: isClosing }">
      <!-- always mounted, so that it can fade out -->
      <WelcomeFlow @update:maximized="isMaximized = $event" @closing="isClosing = true" />
      <template v-if="!accountStore.checking && (accountStore.loggedIn || accountStore.guest)">
        <AppSidebar
          :active="active"
          :maximized="isMaximized"
          @navigate="active = $event"
          @window-close="windowControls?.close()"
          @window-minimize="windowControls?.minimize()"
          @window-maximize="windowControls?.toggleMaximize()"
        />
        <div class="content-col">
          <WindowControls ref="windowControls" guard-mods @update:maximized="isMaximized = $event" @closing="isClosing = true" />
          <main class="content">
            <Transition name="view">
              <HomeView v-if="active === 'home'" key="home" @navigate="active = $event" />
              <SkinsView v-else-if="active === 'skins'" key="skins" />
              <ModsView v-else-if="active === 'mods'" key="mods" />
              <MapView v-else-if="active === 'map'" key="map" />
              <RulesView v-else-if="active === 'rules'" key="rules" />
              <SettingsView v-else-if="active === 'settings'" key="settings" />
              <ProfileView v-else-if="active === 'profile'" :key="`profile:${profileView.nick}`" :nick="profileView.nick" />
            </Transition>
          </main>
        </div>
        <TourOverlay @navigate="active = $event" />
        <Transition name="dim">
          <div v-if="skinsState.elybyLoginPending" class="login-dim"></div>
        </Transition>
      </template>
      <!-- also over the welcome screen: an update must be installable without an account -->
      <ProgressToast />
      <NotificationStack />
      <UpdateModal />
      <ConfirmDialog />
    </div>
  </template>
</template>

<style scoped>
.shell {
  position: relative;
  display: flex;
  flex-direction: column;
  height: 100vh;
  width: 100vw;
  overflow: hidden;
  box-shadow: 0 0 0 1px var(--border), 0 30px 80px -20px rgba(0, 0, 0, 0.7);
  animation: shell-in 0.35s ease;
}

.shell:not(.logs-shell) {
  flex-direction: row;
}

.shell.logs-shell,
.shell.logs-shell.closing {
  animation: none;
}

.shell.maximized {
  box-shadow: none;
}

/* Scoped CSS drops everything after a bare :global(.mac), so these are written as :root.mac / one :global() */
:global(.mac body),
:global(.mac #app) {
  background: transparent;
}

:root.mac .shell {
  border-radius: 16px;
  background: var(--bg);
}

:root.mac .shell.logs-shell {
  border-radius: 14px;
  background: var(--bg);
}

:root.mac .shell.maximized {
  border-radius: 0;
}

.shell.closing {
  animation: shell-out 0.18s ease forwards;
}
@keyframes shell-out {
  from {
    opacity: 1;
  }
  to {
    opacity: 0;
  }
}

.content-col {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
}

.content {
  position: relative;
  flex: 1;
  min-width: 0;
  min-height: 0;
  overflow: hidden;
  padding: 8px 36px 28px;
  display: flex;
  flex-direction: column;
}

.logs-content {
  padding: 12px 16px 16px;
}

.content > * {
  height: 100%;
  min-height: 0;
}

@keyframes shell-in {
  from {
    opacity: 0;
  }
  to {
    opacity: 1;
  }
}

.view-enter-active,
.view-leave-active {
  transition: opacity 0.18s ease;
}
.view-leave-active {
  position: absolute;
  inset: 8px 36px 28px 36px;
  height: auto;
  z-index: 1;
}
.view-enter-from,
.view-leave-to {
  opacity: 0;
}

.login-dim {
  position: absolute;
  inset: 0;
  background: rgba(8, 7, 9, 0.55);
  z-index: 50;
  cursor: default;
}

.dim-enter-active,
.dim-leave-active {
  transition: opacity 0.2s ease;
}
.dim-enter-from,
.dim-leave-to {
  opacity: 0;
}

@media (prefers-reduced-motion: reduce) {
  .shell,
  .shell.closing {
    animation: none;
  }
  .view-enter-active,
  .view-leave-active,
  .dim-enter-active,
  .dim-leave-active {
    transition: none;
  }
}
</style>
