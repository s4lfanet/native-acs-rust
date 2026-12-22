import { storage } from './api';

export type ThemeChoice = 'light' | 'dark' | 'system';
const KEY = 'acs_theme';
const media = matchMedia('(prefers-color-scheme: dark)');

export function themeChoice(): ThemeChoice {
  const v = storage.get('localStorage', KEY);
  return v === 'light' || v === 'dark' ? v : 'system';
}
const apply = (choice: ThemeChoice) => { document.documentElement.dataset.theme = choice === 'system' ? (media.matches ? 'dark' : 'light') : choice; };
export function setTheme(choice: ThemeChoice) { storage.set('localStorage', KEY, choice); apply(choice); }
/** Dipanggil sebelum render pertama. CSP melarang skrip inline, jadi tema dipasang dari bundel. */
export function initTheme() {
  apply(themeChoice());
  media.addEventListener('change', () => apply(themeChoice()));
}
