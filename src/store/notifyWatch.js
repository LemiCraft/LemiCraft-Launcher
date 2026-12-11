import { watch } from 'vue';
import { newsState, fetchNews } from './news.js';
import { accountStore } from './account.js';
import { pushNotification } from './notifications.js';

// New post; the backend drops the notification while the window is in front
const NEWS_CHECK_MS = 5 * 60 * 1000;
const LAST_NEWS_KEY = 'lc-last-news';
let started = false;

export async function notifyNews(post, force = false) {
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    const mentioned = isCurrentPlayerMentioned(post);
    if (mentioned) pushNotification(`Вас упомянули в новости: ${String(post.title ?? '').slice(0, 100)}`, 'info', 7000);
    await invoke('show_news_toast', {
      id: String(post.id),
      title: mentioned ? 'Вас упомянули в новости' : (post.author || 'Новость LemiCraft'),
      body: String(post.title ?? '').slice(0, 140),
      pictureUrl: post.imageUrl ?? null,
      force,
    });
  } catch (err) {
    console.error('failed to show the news notification:', err);
  }
}

function isCurrentPlayerMentioned(post) {
  if (!accountStore.loggedIn || !accountStore.username) return false;
  const username = accountStore.username.trim().replace(/^@/, '').toLocaleLowerCase();
  if (!username) return false;
  return (post.mentions ?? []).some((mention) => {
    const name = String(mention.name ?? '').trim().replace(/^@/, '').toLocaleLowerCase();
    const raw = String(mention.raw ?? '').trim().replace(/^@/, '').toLocaleLowerCase();
    return name === username || raw === username;
  });
}

export async function notifyViolation(violation) {
  const labels = { ban: 'Бан', mute: 'Мут', warn: 'Предупреждение' };
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    await invoke('show_launcher_notification', {
      title: `Новое наказание: ${labels[violation.type] ?? 'Наказание'}`,
      body: String(violation.reason ?? '').slice(0, 180),
      force: false,
    });
  } catch (err) {
    console.error('failed to show the punishment notification:', err);
  }
}

function remembered() {
  try {
    return JSON.parse(localStorage.getItem(LAST_NEWS_KEY) ?? 'null');
  } catch {
    return null;
  }
}

function remember(item) {
  try {
    localStorage.setItem(LAST_NEWS_KEY, JSON.stringify({ id: item.id, at: Date.parse(item.rawDate) || 0 }));
  } catch {
    // without storage every start simply begins from what is on the site now
  }
}

export function startNotifyWatcher() {
  if (started || !window.__TAURI_INTERNALS__) return;
  started = true;

  // the feed asks only while it is on screen; this keeps asking on the other pages and when minimized
  setInterval(() => fetchNews().catch(() => {}), NEWS_CHECK_MS);
  watch(
    () => newsState.items[0],
    (top) => {
      if (!top) return;
      const last = remembered();
      const at = Date.parse(top.rawDate) || 0;
      // newer than the last one seen, not merely another one (a deleted post moves an older one to the top)
      if (last && last.id !== top.id && at > last.at) notifyNews(top);
      if (!last || at >= last.at) remember(top);
    },
    { immediate: true },
  );
}
