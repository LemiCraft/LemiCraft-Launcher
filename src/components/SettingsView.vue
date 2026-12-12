<script setup>
import { startTour } from '../store/tour.js';
import { JVM_PROFILES, profileOf, profileRam, recommendedProfile } from '../utils/jvmProfiles.js';
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue';
import { pushNotification } from '../store/notifications.js';
import { showConfirmDialog } from '../store/confirmDialog.js';
import ArmedResetButton from './ArmedResetButton.vue';
import { ACCENTS, applyAccent, applyGlass, applyMaterial, applyTranslucent } from '../store/appearance.js';
import { entryPoints, loadCachedEntryPoints } from '../store/entryPoints.js';
import EntryPointsModal from './EntryPointsModal.vue';

const scrollEl = ref(null);
const topFaded = ref(false);
const bottomFaded = ref(false);
function onScroll() {
  const el = scrollEl.value;
  if (!el) return;
  topFaded.value = el.scrollTop > 4;
  bottomFaded.value = el.scrollTop + el.clientHeight < el.scrollHeight - 4;
}

const ram = ref(4);
const ramMax = ref(16);
const jvmArgs = ref('');
const onLaunch = ref('hide');
const autoConnect = ref(false);
const autoConnectRoute = ref('direct');
const routes = ref([]);
const showLogs = ref(false);
const crashAnalyzer = ref(true);
const discordRpc = ref(true);
const notifications = ref(true);
const autostart = ref(false);

// kept by the system, not in the settings file
async function toggleAutostart() {
  const next = !autostart.value;
  autostart.value = next;
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    await invoke('set_autostart', { enabled: next });
  } catch (err) {
    autostart.value = !next;
    console.error('failed to change the autostart:', err);
  }
}
const translucent = ref(false);
const windowMaterial = ref('auto');
const accent = ref('coral');
const glass = ref(50);
const materials = ref([]);
const materialMenuOpen = ref(false);
const materialWrapEl = ref(null);
const materialTriggerEl = ref(null);
// The list opens upwards when the scroll area has no room below the button for it
const materialUp = ref(false);
function toggleMaterialMenu() {
  if (!materialMenuOpen.value) {
    const trigger = materialTriggerEl.value?.getBoundingClientRect();
    const box = scrollEl.value?.getBoundingClientRect();
    const need = (materials.value.length + 1) * 38 + 24;
    materialUp.value = !!trigger && !!box && box.bottom - trigger.bottom < need && trigger.top - box.top > need;
  }
  materialMenuOpen.value = !materialMenuOpen.value;
}

// "Off" is a choice of the same list: it is the switch of the translucent window
const materialOptions = computed(() => [{ id: 'off', label: 'Выключено' }, ...materials.value]);
const materialChoice = computed(() => (translucent.value ? windowMaterial.value : 'off'));
const materialLabel = computed(() => materialOptions.value.find((m) => m.id === materialChoice.value)?.label ?? 'Выключено');
function selectMaterial(id) {
  flipSelect(materialTriggerEl.value, () => {
    if (id === 'off') translucent.value = false;
    else {
      windowMaterial.value = id;
      translucent.value = true;
    }
    materialMenuOpen.value = false;
  });
}
const translucencySupported = ref(false);
const gameDir = ref(null);
const defaultGameDir = ref('');
const ramDragging = ref(false);

// Set directly, not tweened — animating toward each drag `input` event yanks the thumb back under the cursor mid-drag
function onRamInput(event) {
  ram.value = Number(event.target.value);
}

const movingFiles = ref(false);

async function pickGameDir() {
  if (!window.__TAURI_INTERNALS__) return;
  const { open } = await import('@tauri-apps/plugin-dialog');
  const picked = await open({ directory: true, title: 'Папка для файлов игры' });
  if (!picked) return;

  const fromDir = gameDir.value || defaultGameDir.value;
  const choice = await showConfirmDialog({
    title: 'Перенести файлы игры?',
    message: 'Перенести уже установленные файлы игры (версии, библиотеки, ресурсы) в новую папку? Если отказаться, при следующем запуске они скачаются заново',
    buttons: [
      { label: 'Да', value: 'move', variant: 'primary' },
      { label: 'Нет', value: 'skip', variant: 'ghost' },
      { label: 'Отмена', value: null, variant: 'ghost' },
    ],
  });
  if (choice === null) return;

  if (choice === 'move') {
    movingFiles.value = true;
    try {
      const { invoke } = await import('@tauri-apps/api/core');
      await invoke('move_game_files', { from: fromDir, to: picked });
      pushNotification('Файлы игры перенесены');
    } catch (err) {
      pushNotification(`Не удалось перенести файлы: ${err}`, 'error');
    } finally {
      movingFiles.value = false;
    }
  }

  gameDir.value = picked;
}

function onResetGameDir() {
  gameDir.value = null;
  pushNotification('Папка с игрой сброшена');
}

// Memory and flags in one choice: it sets both, and any change by hand makes it "own"
const activeProfile = computed(() => profileOf(ram.value, jvmArgs.value, ramMax.value));
const suggestedProfile = computed(() => recommendedProfile(ramMax.value));
const profileMenuOpen = ref(false);
const profileWrapEl = ref(null);
const profileTriggerEl = ref(null);
function chooseProfile(profile) {
  flipSelect(profileTriggerEl.value, () => {
    ram.value = Math.min(profileRam(profile, ramMax.value), ramMax.value);
    jvmArgs.value = profile.args;
    profileMenuOpen.value = false;
  });
}

// the reset is the usual profile, flags and memory both, so that the profile shows "Обычный" and not "Свой"
function onResetJvmArgs() {
  const usual = JVM_PROFILES.find((profile) => profile.id === 'normal');
  ram.value = Math.min(profileRam(usual, ramMax.value), ramMax.value);
  jvmArgs.value = usual.args;
  pushNotification('Выбран профиль «Обычный»');
}

const ON_LAUNCH_OPTIONS = [
  { value: 'none', label: 'Ничего не делать' },
  { value: 'hide', label: 'Скрыть лаунчер' },
  { value: 'close', label: 'Закрыть лаунчер' },
];
const onLaunchLabel = computed(() => ON_LAUNCH_OPTIONS.find((o) => o.value === onLaunch.value)?.label ?? '');
const onLaunchMenuOpen = ref(false);
const onLaunchWrapEl = ref(null);
const onLaunchTriggerEl = ref(null);

const ROUTE_AUTO = { id: 'auto', label: 'Автоматически' };
const routeOptions = computed(() => [ROUTE_AUTO, ...(routes.value.length ? routes.value : [{ id: 'direct', label: 'Напрямую' }])]);
const routeLabel = computed(() => routeOptions.value.find((o) => o.id === autoConnectRoute.value)?.label ?? 'Напрямую');
const routeHint = computed(() => {
  if (autoConnectRoute.value === 'auto') return 'Туда, куда советует последняя проверка подключения, иначе напрямую';
  const route = routes.value.find((r) => r.id === autoConnectRoute.value);
  return route ? `Адрес: ${route.host}` : 'Через какой путь заходить на сервер';
});
const routeMenuOpen = ref(false);
const routeWrapEl = ref(null);
const routeTriggerEl = ref(null);

// the row that appears with the toggle clips its content while it grows, but must not clip the open list
const routeSettled = ref(autoConnect.value);
let routeSettleTimer = null;
watch(autoConnect, (on) => {
  clearTimeout(routeSettleTimer);
  routeSettled.value = false;
  if (!on) routeMenuOpen.value = false;
  else routeSettleTimer = setTimeout(() => (routeSettled.value = true), 320);
});

// FLIP: measure the width before/after so the trigger button animates instead of snapping
function selectOnLaunch(value) {
  flipSelect(onLaunchTriggerEl.value, () => {
    onLaunch.value = value;
    onLaunchMenuOpen.value = false;
  });
}

function selectRoute(id) {
  flipSelect(routeTriggerEl.value, () => {
    autoConnectRoute.value = id;
    routeMenuOpen.value = false;
  });
}

function flipSelect(el, apply) {
  if (!el) {
    apply();
    return;
  }
  const fromWidth = el.getBoundingClientRect().width;
  apply();

  nextTick(() => {
    el.style.transition = 'none';
    el.style.width = 'auto';
    const toWidth = el.getBoundingClientRect().width;
    el.style.width = `${fromWidth}px`;
    void el.offsetWidth;
    el.style.transition = '';
    requestAnimationFrame(() => {
      el.style.width = `${toWidth}px`;
    });
    const clear = () => {
      el.style.width = '';
      el.style.transition = '';
      el.removeEventListener('transitionend', clear);
    };
    el.addEventListener('transitionend', clear);
  });
}

function handleOutsideClick(event) {
  if (onLaunchMenuOpen.value && onLaunchWrapEl.value && !onLaunchWrapEl.value.contains(event.target)) {
    onLaunchMenuOpen.value = false;
  }
  if (routeMenuOpen.value && routeWrapEl.value && !routeWrapEl.value.contains(event.target)) {
    routeMenuOpen.value = false;
  }
  if (profileMenuOpen.value && profileWrapEl.value && !profileWrapEl.value.contains(event.target)) {
    profileMenuOpen.value = false;
  }
  if (materialMenuOpen.value && materialWrapEl.value && !materialWrapEl.value.contains(event.target)) {
    materialMenuOpen.value = false;
  }
}
onMounted(() => document.addEventListener('click', handleOutsideClick));

onMounted(loadCachedEntryPoints);
const entryModalOpen = ref(false);

const entrySummary = computed(() => {
  const probe = entryPoints.probe;
  if (!probe) return 'Сравнит пинг и стабильность разных путей к серверу';
  const best = probe.points.find((p) => p.id === probe.best);
  if (!best) return 'Сервер не отвечает ни по одному пути';
  const ms = best.ping_ms == null ? '' : `, ${Math.round(best.ping_ms)} мс`;
  if (probe.preliminary) return 'Пока мало данных, проверьте ещё раз';
  if (probe.suggestion) return `Лучше всего сейчас: ${best.label}${ms}`;
  if (best.id === 'direct') return `Лучше всего подключаться напрямую${ms}`;
  return 'Прямое подключение подходит, другие не лучше';
});

onUnmounted(() => document.removeEventListener('click', handleOutsideClick));

const settingsLoaded = ref(false);
const appVersion = ref('');

onMounted(async () => {
  if (!window.__TAURI_INTERNALS__) {
    settingsLoaded.value = true;
    nextTick(onScroll);
    return;
  }
  const { invoke } = await import('@tauri-apps/api/core');
  const settings = await invoke('get_settings');
  ram.value = settings.ram_gb;
  jvmArgs.value = settings.jvm_args;
  onLaunch.value = settings.on_launch;
  autoConnect.value = settings.auto_connect;
  autoConnectRoute.value = settings.auto_connect_route ?? 'direct';
  routeSettled.value = settings.auto_connect;
  invoke('get_entry_routes').then((list) => (routes.value = list ?? []), (err) => console.error('failed to read the routes:', err));
  showLogs.value = settings.show_logs;
  crashAnalyzer.value = settings.crash_analyzer;
  discordRpc.value = settings.discord_rpc;
  notifications.value = settings.notifications ?? true;
  invoke('get_autostart').then((on) => (autostart.value = !!on), () => {});
  translucent.value = settings.translucent;
  windowMaterial.value = settings.window_material ?? 'auto';
  accent.value = settings.accent ?? 'coral';
  glass.value = settings.glass ?? 50;
  translucencySupported.value = await invoke('get_translucency_support');
  invoke('get_window_materials').then((list) => {
    materials.value = list ?? [];
    // a saved value that this system does not have (the old "auto", for one) becomes the usual material
    if (materials.value.length && !materials.value.some((m) => m.id === windowMaterial.value)) {
      windowMaterial.value = materials.value.find((m) => m.id === 'acrylic')?.id ?? materials.value[0].id;
    }
    applyMaterial(windowMaterial.value);
  }, () => {});
  gameDir.value = settings.game_dir;
  defaultGameDir.value = await invoke('get_default_game_dir');
  invoke('get_total_ram_gb').then((total) => {
    if (total) ramMax.value = total;
  });
  settingsLoaded.value = true;
  nextTick(onScroll);

  const { getVersion } = await import('@tauri-apps/api/app');
  appVersion.value = await getVersion();
});

let saveTimer = null;
// The backdrop follows the choice at once; the settings file is written a moment later
// the class lets the colour fade; it is put on at the first change, not at the start, so the start does not animate
watch(accent, (id) => {
  document.documentElement.classList.add('accent-anim');
  applyAccent(id);
});
watch(glass, (value) => applyGlass(value));

const pause = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
let materialSwitch = 0;
watch([translucent, windowMaterial], async ([on, material], [wasOn, wasMaterial]) => {
  if (!settingsLoaded.value || !translucencySupported.value) return;
  const { invoke } = await import('@tauri-apps/api/core');
  const root = document.documentElement;
  const turn = ++materialSwitch;
  if (on && wasOn && material !== wasMaterial) {
    // The system swaps one backdrop for another in an instant, so the page covers the swap: it turns opaque,
    // the backdrop changes behind it, and it turns translucent again
    root.classList.add('theme-anim', 'switching');
    await pause(180);
    if (turn !== materialSwitch) return;
    applyMaterial(material);
    await invoke('apply_window_effect', { enabled: on, material }).catch(() => {});
    await pause(90);
    if (turn === materialSwitch) root.classList.remove('switching');
    return;
  }
  root.classList.remove('switching');
  applyMaterial(material);
  applyTranslucent(on, { animate: true });
  invoke('apply_window_effect', { enabled: on, material }).catch(() => {});
});

watch([ram, jvmArgs, onLaunch, autoConnect, autoConnectRoute, showLogs, crashAnalyzer, discordRpc, notifications, translucent, windowMaterial, accent, glass, gameDir], () => {
  if (!settingsLoaded.value || !window.__TAURI_INTERNALS__) return;
  clearTimeout(saveTimer);
  saveTimer = setTimeout(async () => {
    const { invoke } = await import('@tauri-apps/api/core');
    await invoke('save_settings', {
      settings: {
        ram_gb: Number(ram.value),
        jvm_args: jvmArgs.value,
        on_launch: onLaunch.value,
        auto_connect: autoConnect.value,
        auto_connect_route: autoConnectRoute.value,
        show_logs: showLogs.value,
        crash_analyzer: crashAnalyzer.value,
        discord_rpc: discordRpc.value,
        notifications: notifications.value,
        translucent: translucent.value,
        window_material: windowMaterial.value,
        accent: accent.value,
        glass: Number(glass.value),
        game_dir: gameDir.value,
      },
    });
  }, 350);
});

onUnmounted(() => {
  clearTimeout(saveTimer);
});
</script>

<template>
  <div class="settings">
    <h1>Настройки</h1>

    <div class="settings-scroll-wrap">

    <div class="settings-scroll edge-fade" :class="{ 'edge-top': topFaded, 'edge-bottom': bottomFaded }" ref="scrollEl" @scroll="onScroll">
    <div class="settings-body">
    <Transition name="crossfade">
    <div v-if="!settingsLoaded" key="loading" class="settings-skeleton">
      <div v-for="i in 3" :key="i" class="group-skeleton">
        <span class="sk-line short"></span>
        <span class="sk-line"></span>
        <span class="sk-line"></span>
      </div>
    </div>

    <div v-else key="content" class="settings-groups">
    <section class="group">
      <h2>Ресурсы</h2>
      <div class="row">
        <div class="row-text">
          <span class="row-title">Профиль производительности</span>
          <Transition name="sub" mode="out-in">
            <span :key="activeProfile?.id ?? 'own'" class="row-sub">{{ activeProfile ? activeProfile.hint : 'Свои значения памяти и флагов, выбранные вручную' }}</span>
          </Transition>
        </div>
        <div class="dropdown-wrap" ref="profileWrapEl">
          <button class="dropdown-trigger" ref="profileTriggerEl" @click="profileMenuOpen = !profileMenuOpen">
            {{ activeProfile ? activeProfile.label : 'Свой' }}
            <svg viewBox="0 0 24 24" width="13" height="13" fill="currentColor" :class="{ open: profileMenuOpen }"><path d="M7 10l5 5 5-5H7Z"/></svg>
          </button>
          <Transition name="dropdown">
            <div v-if="profileMenuOpen" class="dropdown-menu wide">
              <button
                v-for="profile in JVM_PROFILES"
                :key="profile.id"
                class="dropdown-item"
                :class="{ active: activeProfile?.id === profile.id }"
                @click="chooseProfile(profile)"
              >
                {{ profile.label }}
                <span v-if="suggestedProfile.id === profile.id" class="profile-rec">для вашего ПК</span>
              </button>
            </div>
          </Transition>
        </div>
      </div>
      <div class="row">
        <div class="row-text">
          <span class="row-title">Выделено памяти</span>
          <span class="row-sub">Рекомендуем не больше половины от общего объёма ОЗУ</span>
        </div>
        <div class="ram-control">
          <input
            type="range"
            aria-label="Выделено памяти"
            :aria-valuetext="`${ram} ГБ`"
            min="1"
            :max="ramMax"
            step="1"
            :value="ram"
            @input="onRamInput"
            :class="{ dragging: ramDragging }"
            @mousedown="ramDragging = true"
            @touchstart="ramDragging = true"
            @mouseup="ramDragging = false"
            @touchend="ramDragging = false"
            @blur="ramDragging = false"
          />
          <span class="ram-value mono" :class="{ dragging: ramDragging }">{{ ram }} ГБ</span>
        </div>
      </div>
      <div class="row row-col">
        <div class="row-text">
          <span class="row-title">Аргументы JVM</span>
          <span class="row-sub">Дополнительные флаги для запуска Java</span>
        </div>
        <div class="path-row">
          <input type="text" class="text-input mono" v-model="jvmArgs" aria-label="Аргументы JVM" spellcheck="false" />
          <ArmedResetButton title="Вернуть профиль «Обычный»" @confirm="onResetJvmArgs" />
        </div>
      </div>
      <div class="row row-col">
        <div class="row-text">
          <span class="row-title">Папка с игрой</span>
          <span class="row-sub">Куда устанавливаются файлы Minecraft (версии, библиотеки, моды, сохранения)</span>
        </div>
        <div class="path-row">
          <span class="path-value mono">{{ gameDir || defaultGameDir }}</span>
          <button class="browse-btn" :disabled="movingFiles" @click="pickGameDir">{{ movingFiles ? 'Переношу файлы...' : 'Обзор...' }}</button>
          <ArmedResetButton v-if="gameDir" title="Сбросить папку с игрой" :disabled="movingFiles" @confirm="onResetGameDir" />
        </div>
      </div>
    </section>

    <section class="group">
      <h2>Поведение лаунчера</h2>
      <div class="row">
        <div class="row-text">
          <span class="row-title">При запуске игры</span>
          <span class="row-sub">Что делать с окном лаунчера, пока вы в игре</span>
        </div>
        <div class="dropdown-wrap" ref="onLaunchWrapEl">
          <button class="dropdown-trigger" ref="onLaunchTriggerEl" @click="onLaunchMenuOpen = !onLaunchMenuOpen">
            {{ onLaunchLabel }}
            <svg viewBox="0 0 24 24" width="13" height="13" fill="currentColor" :class="{ open: onLaunchMenuOpen }"><path d="M7 10l5 5 5-5H7Z"/></svg>
          </button>
          <Transition name="dropdown">
            <div v-if="onLaunchMenuOpen" class="dropdown-menu">
              <button
                v-for="opt in ON_LAUNCH_OPTIONS"
                :key="opt.value"
                class="dropdown-item"
                :class="{ active: onLaunch === opt.value }"
                @click="selectOnLaunch(opt.value)"
              >
                {{ opt.label }}
              </button>
            </div>
          </Transition>
        </div>
      </div>
      <div class="row">
        <div class="row-text">
          <span class="row-title">Автоподключение к lemicraft.ru</span>
          <span class="row-sub">Сразу зайти на сервер при запуске игры</span>
        </div>
        <button class="toggle" role="switch" :aria-checked="autoConnect" aria-label="Автоподключение к lemicraft.ru" :class="{ on: autoConnect }" @click="autoConnect = !autoConnect">
          <span class="knob"></span>
        </button>
      </div>
      <div class="route-wrap" :class="{ expanded: autoConnect, settled: routeSettled }">
        <div class="route-inner">
          <div class="row">
            <div class="row-text">
              <span class="row-title">Подключаться через</span>
              <Transition name="sub" mode="out-in"><span :key="routeHint" class="row-sub">{{ routeHint }}</span></Transition>
            </div>
            <div class="dropdown-wrap" ref="routeWrapEl">
              <button class="dropdown-trigger" ref="routeTriggerEl" :tabindex="autoConnect ? 0 : -1" @click="routeMenuOpen = !routeMenuOpen">
                {{ routeLabel }}
                <svg viewBox="0 0 24 24" width="13" height="13" fill="currentColor" :class="{ open: routeMenuOpen }"><path d="M7 10l5 5 5-5H7Z"/></svg>
              </button>
              <Transition name="dropdown">
                <div v-if="routeMenuOpen" class="dropdown-menu">
                  <button
                    v-for="opt in routeOptions"
                    :key="opt.id"
                    class="dropdown-item"
                    :class="{ active: autoConnectRoute === opt.id }"
                    @click="selectRoute(opt.id)"
                  >
                    {{ opt.label }}
                  </button>
                </div>
              </Transition>
            </div>
          </div>
        </div>
      </div>
      <div class="row">
        <div class="row-text">
          <span class="row-title">Показывать окно с логами</span>
          <span class="row-sub">Открывать окно логов игры автоматически при запуске</span>
        </div>
        <button class="toggle" role="switch" :aria-checked="showLogs" aria-label="Показывать окно с логами" :class="{ on: showLogs }" @click="showLogs = !showLogs">
          <span class="knob"></span>
        </button>
      </div>
      <div class="row">
        <div class="row-text">
          <span class="row-title">Анализатор крашей</span>
          <span class="row-sub">Открывать окно логов, если игра завершилась аварийно</span>
        </div>
        <button class="toggle" role="switch" :aria-checked="crashAnalyzer" aria-label="Анализатор крашей" :class="{ on: crashAnalyzer }" @click="crashAnalyzer = !crashAnalyzer">
          <span class="knob"></span>
        </button>
      </div>
      <div class="row">
        <div class="row-text">
          <span class="row-title">Discord Rich Presence</span>
          <span class="row-sub">Показывать в статусе Discord, что вы играете на LemiCraft</span>
        </div>
        <button class="toggle" role="switch" :aria-checked="discordRpc" aria-label="Discord Rich Presence" :class="{ on: discordRpc }" @click="discordRpc = !discordRpc">
          <span class="knob"></span>
        </button>
      </div>
      <div class="row">
        <div class="row-text">
          <span class="row-title">Уведомления</span>
          <span class="row-sub">О новых новостях, пока лаунчер свёрнут</span>
        </div>
        <button class="toggle" role="switch" :aria-checked="notifications" aria-label="Уведомления" :class="{ on: notifications }" @click="notifications = !notifications">
          <span class="knob"></span>
        </button>
      </div>
      <div class="row">
        <div class="row-text">
          <span class="row-title">Запускать вместе с системой</span>
          <span class="row-sub">Лаунчер откроется свёрнутым при входе в систему</span>
        </div>
        <button class="toggle" role="switch" :aria-checked="autostart" aria-label="Запускать вместе с системой" :class="{ on: autostart }" @click="toggleAutostart">
          <span class="knob"></span>
        </button>
      </div>
    </section>

    <section class="group">
      <h2>Подключение</h2>
      <div class="row">
        <div class="row-text">
          <span class="row-title">Подбор подключения</span>
          <Transition name="sub" mode="out-in"><span :key="entrySummary" class="row-sub">{{ entrySummary }}</span></Transition>
        </div>
        <button class="browse-btn" @click="entryModalOpen = true">Открыть</button>
      </div>
    </section>

    <section class="group">
      <h2>Внешний вид</h2>
      <div class="row">
        <div class="row-text">
          <span class="row-title">Цвет акцента</span>
          <span class="row-sub">Цвет кнопок, подсветки и переключателей</span>
        </div>
        <div class="accent-swatches" role="radiogroup" aria-label="Цвет акцента">
          <button
            v-for="option in ACCENTS"
            :key="option.id"
            type="button"
            class="swatch"
            role="radio"
            :aria-checked="accent === option.id"
            :aria-label="option.label"
            :title="option.label"
            :class="{ on: accent === option.id }"
            :style="{ '--swatch': option.color }"
            @click="accent = option.id"
          ></button>
        </div>
      </div>
      <div v-if="translucencySupported" class="row">
        <div class="row-text">
          <span class="row-title">Материал окна</span>
          <span class="row-sub">Фон окна, сквозь который видны обои и окна позади. Mica берёт цвета обоев, акрил размывает то, что за окном</span>
        </div>
        <div class="dropdown-wrap" ref="materialWrapEl">
          <button class="dropdown-trigger" ref="materialTriggerEl" @click="toggleMaterialMenu">
            {{ materialLabel }}
            <svg viewBox="0 0 24 24" width="13" height="13" fill="currentColor" :class="{ open: materialMenuOpen }"><path d="M7 10l5 5 5-5H7Z"/></svg>
          </button>
          <Transition name="dropdown">
            <div v-if="materialMenuOpen" class="dropdown-menu" :class="{ up: materialUp }">
              <button
                v-for="opt in materialOptions"
                :key="opt.id"
                class="dropdown-item"
                :class="{ active: materialChoice === opt.id }"
                @click="selectMaterial(opt.id)"
              >
                {{ opt.label }}
              </button>
            </div>
          </Transition>
        </div>
      </div>
      <div v-if="translucencySupported && translucent" class="row">
        <div class="row-text">
          <span class="row-title">Прозрачность</span>
          <span class="row-sub">Сколько фона окна видно сквозь страницу</span>
        </div>
        <div class="ram-control">
          <input type="range" aria-label="Прозрачность" min="0" max="100" step="5" v-model.number="glass" />
          <span class="ram-value mono">{{ glass }}%</span>
        </div>
      </div>
    </section>

    <section class="group">
      <h2>О лаунчере</h2>
      <div class="row">
        <div class="row-text">
          <span class="row-title">Экскурсия по лаунчеру</span>
          <span class="row-sub">Покажет, что где находится, и поможет войти, выбрать скин и запустить игру</span>
        </div>
        <button class="browse-btn" @click="startTour">Пройти заново</button>
      </div>
      <div class="row">
        <div class="row-text">
          <span class="row-title">Версия</span>
          <span class="row-sub">LemiCraft Launcher</span>
        </div>
        <span class="version mono">{{ appVersion || '…' }}</span>
      </div>
    </section>

    </div>
    </Transition>
    </div>
    </div>

    </div>
    <EntryPointsModal v-model="entryModalOpen" />
  </div>
</template>

<style scoped>
.settings {
  display: flex;
  flex-direction: column;
  gap: 22px;
  height: 100%;
  min-height: 0;
}

.settings-scroll-wrap {
  position: relative;
  min-height: 0;
  flex: 1;
}

.settings-scroll {
  height: 100%;
  overflow-y: auto;
  overflow-x: hidden;
  padding-right: 4px;
}

/* Not on .settings itself — App.vue's page-switch transition applies position: absolute to that */
.settings-body {
  position: relative;
}

.settings-groups,
.settings-skeleton {
  display: flex;
  flex-direction: column;
  gap: 22px;
}

.crossfade-enter-active,
.crossfade-leave-active {
  transition: opacity 0.25s ease;
}
.crossfade-enter-from,
.crossfade-leave-to {
  opacity: 0;
}
.crossfade-leave-active {
  position: absolute;
  left: 0;
  right: 4px;
}

@keyframes pulse {
  0%, 100% {
    opacity: 1;
  }
  50% {
    opacity: 0.35;
  }
}

.group-skeleton {
  display: flex;
  flex-direction: column;
  gap: 10px;
  max-width: 760px;
  background: var(--card);
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  padding: 18px 20px;
}

.sk-line {
  display: block;
  height: 13px;
  width: 100%;
  border-radius: 6px;
  background: var(--surface-2);
  animation: pulse 1.4s ease-in-out infinite;
}
.sk-line.short {
  width: 40%;
}

.group {
  animation: group-in 0.35s cubic-bezier(0.16, 1, 0.3, 1) backwards;
}
.group:nth-of-type(2) {
  animation-delay: 40ms;
}
.group:nth-of-type(3) {
  animation-delay: 80ms;
}

@keyframes group-in {
  from {
    opacity: 0;
    transform: translateY(6px);
  }
  to {
    opacity: 1;
    transform: translateY(0);
  }
}

.settings h1 {
  font-size: 26px;
  font-weight: 800;
  color: var(--text);
}

.group {
  max-width: 760px;
  background: var(--card);
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  padding: 8px 20px;
}

.group h2 {
  font-size: 13px;
  font-weight: 600;
  color: var(--text-muted);
  padding: 14px 0 6px;
}

.row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 20px;
  padding: 14px 0;
  border-top: 1px solid var(--border);
}
.group h2 + .row {
  border-top: none;
}

/* grows open with the toggle; its content is clipped only while that happens, so the open list is not */
.route-wrap {
  display: grid;
  grid-template-rows: 0fr;
  transition: grid-template-rows 0.28s ease;
}
.route-wrap.expanded {
  grid-template-rows: 1fr;
}
.route-inner {
  min-height: 0;
  overflow: hidden;
}
.route-wrap:not(.expanded) .route-inner {
  visibility: hidden;
  transition: visibility 0s 0.28s;
}
.route-wrap.settled .route-inner {
  overflow: visible;
}

.row-text {
  display: flex;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
}

.row-col {
  flex-direction: column;
  align-items: stretch;
  gap: 10px;
}

.text-input {
  width: 100%;
  flex: 1;
  min-width: 0;
  padding: 0 12px;
  border-radius: 8px;
  border: 1px solid var(--border);
  background: var(--surface-2);
  color: var(--text);
  font-size: 13px;
  min-height: 36px;
}
.text-input:focus {
  border-color: var(--accent);
}

.path-row {
  display: flex;
  align-items: center;
  gap: 8px;
}

.path-value {
  flex: 1;
  min-width: 0;
  padding: 9px 12px;
  border-radius: 8px;
  border: 1px solid var(--border);
  background: var(--surface-2);
  color: var(--text-muted);
  font-size: 12px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.browse-btn {
  flex-shrink: 0;
  padding: 0 16px;
  border-radius: 8px;
  border: 1px solid var(--border);
  background: var(--surface-2);
  color: var(--text);
  font-size: 13px;
  font-weight: 600;
  cursor: pointer;
  transition: background 0.15s ease, transform var(--d-fast) var(--ease-out);
  min-height: 36px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
}
.browse-btn:hover:not(:disabled) {
  background: var(--surface-hover);
}
.browse-btn:disabled {
  opacity: 0.6;
  cursor: default;
}

.row-title {
  font-size: 14px;
  font-weight: 600;
  color: var(--text);
}

.row-sub {
  font-size: 12.5px;
  color: var(--text-muted);
}

/* a hint that changes with the choice fades into the new text */
/* a menu whose items carry a note is as wide as its widest item, and no item breaks into two lines */
.dropdown-menu.wide {
  min-width: max-content;
}
.dropdown-menu.wide .dropdown-item {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 18px;
  white-space: nowrap;
}
.profile-rec {
  margin-left: 0;
  font-size: 11px;
  font-weight: 500;
  color: var(--text-faint);
}
.sub-enter-active {
  transition: opacity 0.24s ease, transform 0.26s cubic-bezier(0.2, 0.7, 0.2, 1);
}
.sub-leave-active {
  transition: opacity 0.12s ease;
}
.sub-enter-from {
  opacity: 0;
  transform: translateY(3px);
}
.sub-leave-to {
  opacity: 0;
}
@media (prefers-reduced-motion: reduce) {
  .sub-enter-active,
  .sub-leave-active {
    transition: none;
  }
}

.accent-swatches {
  display: flex;
  gap: 8px;
  flex-shrink: 0;
}
.swatch {
  width: 24px;
  height: 24px;
  border-radius: 50%;
  border: 2px solid transparent;
  background: var(--swatch);
  box-shadow: 0 0 0 1px rgba(255, 255, 255, 0.14) inset;
  cursor: pointer;
  transition: transform var(--d-fast) var(--ease-out), border-color var(--d-base) ease;
}
.swatch:hover {
  transform: scale(1.12);
}
.swatch.on {
  border-color: var(--text);
}

.ram-control {
  display: flex;
  align-items: center;
  gap: 12px;
  flex-shrink: 0;
}

.ram-control input[type='range'] {
  width: 140px;
  height: 24px;
  accent-color: var(--accent);
}
.ram-control input[type='range']::-webkit-slider-thumb {
  transition: transform 0.12s ease;
}
.ram-control input[type='range'].dragging::-webkit-slider-thumb,
.ram-control input[type='range']:active::-webkit-slider-thumb {
  transform: scale(1.25);
}

.ram-value {
  font-size: 13px;
  font-weight: 600;
  color: var(--text);
  width: 48px;
  text-align: right;
  transition: color 0.15s ease, transform 0.12s ease;
}
.ram-value.dragging {
  color: var(--accent);
  transform: scale(1.08);
}

.dropdown-wrap {
  position: relative;
  flex-shrink: 0;
}

.dropdown-trigger {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 0 14px;
  border-radius: 8px;
  border: 1px solid var(--border);
  background: var(--surface-2);
  color: var(--text);
  font-size: 13px;
  font-weight: 600;
  cursor: pointer;
  white-space: nowrap;
  overflow: hidden;
  transition: background 0.15s ease, width 0.22s ease;
  min-height: 36px;
}
.dropdown-trigger:hover {
  background: var(--surface-hover);
}
.dropdown-trigger svg {
  color: var(--text-faint);
  transition: transform 0.15s ease;
}
.dropdown-trigger svg.open {
  transform: rotate(180deg);
}

.dropdown-menu {
  position: absolute;
  top: calc(100% + 6px);
  right: 0;
  z-index: 10;
  min-width: 180px;
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: 6px;
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: 10px;
  box-shadow: var(--shadow-pop);
}

.dropdown-menu.up {
  top: auto;
  bottom: calc(100% + 6px);
}

.dropdown-item {
  padding: 8px 10px;
  border-radius: 7px;
  border: none;
  background: transparent;
  color: var(--text-muted);
  font-size: 13px;
  font-weight: 600;
  text-align: left;
  cursor: pointer;
  transition: background 0.15s ease, color 0.15s ease;
}
.dropdown-item:hover {
  background: var(--surface-2);
  color: var(--text);
}
.dropdown-item.active {
  color: var(--accent);
}

.dropdown-enter-active,
.dropdown-leave-active {
  transition: opacity 0.12s ease, transform 0.12s ease;
}
.dropdown-enter-from,
.dropdown-leave-to {
  opacity: 0;
  transform: translateY(-4px);
}

.toggle {
  width: 40px;
  height: 24px;
  border-radius: 999px;
  border: none;
  background: var(--surface-2);
  padding: 3px;
  cursor: pointer;
  flex-shrink: 0;
  transition: background 0.15s ease;
}
.toggle.on {
  background: var(--accent);
}

.knob {
  display: block;
  width: 18px;
  height: 18px;
  border-radius: 50%;
  background: #fff;
  transition: transform 0.15s ease;
}
.toggle.on .knob {
  transform: translateX(16px);
}

.version {
  border: 0;
  padding: 4px 7px;
  border-radius: var(--radius-sm);
  background: transparent;
  font-family: var(--font-mono);
  font-size: 13px;
  color: var(--text-muted);
}


@media (prefers-reduced-motion: reduce) {
  .group {
    animation: none;
  }
  .sk-line {
    animation: none;
  }
  .crossfade-enter-active,
  .crossfade-leave-active {
    transition: none;
  }
}
</style>
