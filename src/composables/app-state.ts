import { ref, shallowRef } from 'vue';
import type { Toast, ToastType } from '@/types';

// ---- Pages & logs ---------------------------------------------------------

export const Pages = {
  HOME: 'home',
  PLAYGROUND: 'playground',
} as const;
export type Pages = (typeof Pages)[keyof typeof Pages];

export type LogType = 'info' | 'error' | 'warning' | 'debug';

export interface AppLogObject {
  type: LogType;
  message: string;
  timestamp: Date;
}

const MAX_LOGS = 500;

const page = ref<Pages>(Pages.HOME);
const logs = shallowRef<AppLogObject[]>([]);

export function setPage(newPage: Pages) {
  page.value = newPage;
}

export function addLog(type: LogType, message: string): void;
export function addLog(message: string): void;
export function addLog(typeOrMessage: string, maybeMessage?: string): void {
  const isExplicitType =
    maybeMessage !== undefined && ['info', 'error', 'warning', 'debug'].includes(typeOrMessage);
  const type = (isExplicitType ? typeOrMessage : 'info') as LogType;
  const message = isExplicitType ? maybeMessage! : typeOrMessage;
  const next = [...logs.value, { type, message, timestamp: new Date() }];
  logs.value = next.length > MAX_LOGS ? next.slice(next.length - MAX_LOGS) : next;
}

export function clearLogs() {
  logs.value = [];
}

// ---- Toasts ---------------------------------------------------------------

const MAX_TOASTS = 5;
const toasts = ref<Toast[]>([]);
let nextToastId = 1;

export function dismissToast(id: number) {
  toasts.value = toasts.value.filter((toast) => toast.id !== id);
}

export function pushToast(type: ToastType, message: string, duration = 4500) {
  const id = nextToastId++;
  const next = [...toasts.value, { id, type, message }];
  toasts.value = next.length > MAX_TOASTS ? next.slice(next.length - MAX_TOASTS) : next;
  if (duration > 0) {
    setTimeout(() => dismissToast(id), duration);
  }
  return id;
}

// ---- Theme ----------------------------------------------------------------

export type ThemePreference = 'light' | 'dark' | 'system';

const THEME_STORAGE_KEY = 'dqc-theme';
const themePreference = ref<ThemePreference>('system');
const isDark = ref(false);
let themeInitialized = false;

function resolveDark(pref: ThemePreference): boolean {
  if (pref === 'dark') return true;
  if (pref === 'light') return false;
  return window.matchMedia?.('(prefers-color-scheme: dark)').matches ?? false;
}

function applyTheme() {
  isDark.value = resolveDark(themePreference.value);
  document.documentElement.classList.toggle('dark', isDark.value);
}

export function initTheme() {
  if (themeInitialized || typeof window === 'undefined') return;
  themeInitialized = true;
  try {
    const stored = localStorage.getItem(THEME_STORAGE_KEY);
    if (stored === 'light' || stored === 'dark' || stored === 'system') {
      themePreference.value = stored;
    }
  } catch {
    // localStorage may be unavailable; fall back to system preference.
  }
  applyTheme();
  window.matchMedia?.('(prefers-color-scheme: dark)').addEventListener('change', () => {
    if (themePreference.value === 'system') applyTheme();
  });
}

export function toggleTheme() {
  themePreference.value = isDark.value ? 'light' : 'dark';
  try {
    localStorage.setItem(THEME_STORAGE_KEY, themePreference.value);
  } catch {
    // ignore persistence errors
  }
  applyTheme();
}

// ---- Public accessors -----------------------------------------------------

export function useGlobalState() {
  return { page, setPage, logs, addLog, clearLogs };
}

export function useToasts() {
  return { toasts, pushToast, dismissToast };
}

export function useTheme() {
  return { preference: themePreference, isDark, toggleTheme, initTheme };
}
