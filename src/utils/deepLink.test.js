import { describe, expect, it } from 'vitest';
import { parseDeepLink } from './deepLink.js';

describe('parseDeepLink', () => {
  it('takes the pages the launcher can open', () => {
    expect(parseDeepLink('lemicraft://import/ABC123')).toEqual({ type: 'import', code: 'ABC123' });
    expect(parseDeepLink('lemicraft://news/42')).toEqual({ type: 'news', id: '42' });
    expect(parseDeepLink('lemicraft://profile/KOTOKOPOLb')).toEqual({ type: 'profile', nick: 'KOTOKOPOLb' });
    expect(parseDeepLink('lemicraft://page/mods')).toEqual({ type: 'page', page: 'mods' });
    expect(parseDeepLink('lemicraft://page/skins/')).toEqual({ type: 'page', page: 'skins' });
  });

  it('refuses what is not a plain nick, id or page', () => {
    for (const bad of [
      'lemicraft://profile/a b',
      'lemicraft://profile/../../x',
      'lemicraft://profile/' + 'a'.repeat(17),
      'lemicraft://news/<script>',
      'lemicraft://page/logs',
      'lemicraft://page/',
      'lemicraft://play',
      'lemicraft://import/',
      'https://lemicraft.ru/news/1',
      '',
      null,
    ]) {
      expect(parseDeepLink(bad), String(bad)).toBeNull();
    }
  });

  it('survives a link that is not valid percent-encoding', () => {
    expect(parseDeepLink('lemicraft://profile/%E0%A4%A')).toBeNull();
  });
});
