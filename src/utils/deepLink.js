// The lemicraft:// links that open a page of the launcher. A link only opens a page: it never starts the game,
// installs or changes anything, because anyone can put a link on a web page.
const PAGES = ['home', 'skins', 'mods', 'settings'];
const NICK = /^[A-Za-z0-9_]{1,16}$/;
const NEWS_ID = /^[A-Za-z0-9_-]{1,40}$/;

/** { type: 'import', code } | { type: 'news', id } | { type: 'profile', nick } | { type: 'page', page } | null */
export function parseDeepLink(url) {
  const match = /^lemicraft:\/\/([a-z]+)\/?([^?#]*)/i.exec(String(url ?? '').trim());
  if (!match) return null;
  const kind = match[1].toLowerCase();
  let value;
  try {
    value = decodeURIComponent(match[2].replace(/\/+$/, ''));
  } catch {
    return null;
  }
  if (kind === 'import') return value ? { type: 'import', code: value } : null;
  if (kind === 'news') return NEWS_ID.test(value) ? { type: 'news', id: value } : null;
  if (kind === 'profile') return NICK.test(value) ? { type: 'profile', nick: value } : null;
  if (kind === 'page') return PAGES.includes(value) ? { type: 'page', page: value } : null;
  return null;
}
