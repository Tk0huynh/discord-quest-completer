import { ref } from 'vue';

export type ThemePreference = 'light' | 'dark' | 'system';

const STORAGE_KEY = 'dqc-theme';

const preference = ref<ThemePreference>('system');
const isDark = ref(false);
let initialized = false;

function resolveDark(pref: ThemePreference): boolean {
  if (pref === 'dark') return true;
  if (pref === 'light') return false;
  return window.matchMedia?.('(prefers-color-scheme: dark)').matches ?? false;
}

function apply() {
  isDark.value = resolveDark(preference.value);
  document.documentElement.classList.toggle('dark', isDark.value);
}

export function initTheme() {
  if (initialized || typeof window === 'undefined') return;
  initialized = true;
  try {
    const stored = localStorage.getItem(STORAGE_KEY);
    if (stored === 'light' || stored === 'dark' || stored === 'system') {
      preference.value = stored;
    }
  } catch {
    // localStorage may be unavailable; fall back to system preference.
  }
  apply();
  window.matchMedia?.('(prefers-color-scheme: dark)').addEventListener('change', () => {
    if (preference.value === 'system') apply();
  });
}

function toggleTheme() {
  preference.value = isDark.value ? 'light' : 'dark';
  try {
    localStorage.setItem(STORAGE_KEY, preference.value);
  } catch {
    // ignore persistence errors
  }
  apply();
}

export function useTheme() {
  return { preference, isDark, toggleTheme, initTheme };
}
