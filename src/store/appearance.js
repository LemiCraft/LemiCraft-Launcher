// Backdrop translucency is only real while the backend has the OS blur applied; the class just lets the page's own backgrounds show it
// The accent colours a player can pick: the colour, its hover shade and the text on it
export const ACCENTS = [
  { id: 'coral', label: 'Коралловый', color: '#ff5f5f', hover: '#ff7373', on: '#1a0f0f' },
  { id: 'amber', label: 'Янтарный', color: '#f5a623', hover: '#ffb84d', on: '#1f1405' },
  { id: 'green', label: 'Зелёный', color: '#4ac978', hover: '#6fe09a', on: '#07170d' },
  { id: 'blue', label: 'Голубой', color: '#4da3ff', hover: '#70b8ff', on: '#06121f' },
  { id: 'violet', label: 'Фиолетовый', color: '#a07aff', hover: '#b79bff', on: '#120a24' },
  { id: 'pink', label: 'Розовый', color: '#ff6bb8', hover: '#ff8ccb', on: '#20091a' },
];

export function applyAccent(id) {
  const style = document.documentElement.style;
  const accent = ACCENTS.find((a) => a.id === id);
  // the usual colour is the one of the stylesheet, so nothing is set for it
  if (!accent || accent.id === 'coral') {
    for (const name of ['--accent', '--accent-hover', '--accent-text-on']) style.removeProperty(name);
    return;
  }
  style.setProperty('--accent', accent.color);
  style.setProperty('--accent-hover', accent.hover);
  style.setProperty('--accent-text-on', accent.on);
}

// 0 to 100 from the opaque to the transparent end; 50 is the usual look
export function applyGlass(value) {
  const v = Math.max(0, Math.min(100, Number(value ?? 50)));
  document.documentElement.style.setProperty('--glass', (1.6 - v * 0.012).toFixed(3));
}

// The page tunes the transparency of its surfaces to the backdrop it sits on
export function applyMaterial(id) {
  document.documentElement.dataset.material = id || '';
}

export function applyTranslucent(on, { animate = false } = {}) {
  const root = document.documentElement;
  // Stays on after the first toggle; kept off for the startup state so it doesn't fade in from opaque
  if (animate) root.classList.add('theme-anim');
  root.classList.toggle('translucent', on);
}
