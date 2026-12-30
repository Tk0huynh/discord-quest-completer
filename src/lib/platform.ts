export const EXECUTABLE_OS = {
  WINDOWS: 'win32',
  DARWIN: 'darwin',
  LINUX: 'linux',
  ANDROID: 'android',
  IOS: 'ios',
} as const;

export const APP_VERSION = '26.12.30';

/** Current platform in the same vocabulary as Discord's executable `os` field. */
export function getCurrentOS(): string {
  const platform = String(
    (window as any).__TAURI_INTERNALS__?.platform || navigator.platform || navigator.userAgent || '',
  ).toLowerCase();

  if (platform.includes('win')) return EXECUTABLE_OS.WINDOWS;
  if (platform.includes('mac') || platform.includes('darwin')) return EXECUTABLE_OS.DARWIN;
  if (platform.includes('linux') || platform.includes('x11')) return EXECUTABLE_OS.LINUX;

  return EXECUTABLE_OS.WINDOWS;
}

export function isMacOS(): boolean {
  return getCurrentOS() === EXECUTABLE_OS.DARWIN;
}

export function platformLabel(os: string): string {
  switch (os) {
    case EXECUTABLE_OS.WINDOWS:
      return 'Windows';
    case EXECUTABLE_OS.DARWIN:
      return 'macOS';
    case EXECUTABLE_OS.LINUX:
      return 'Linux';
    default:
      return os;
  }
}

/** True when running inside the Tauri webview (false in a plain browser / vitest). */
export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

/** Normalizes errors thrown by Tauri `invoke` (usually plain strings) into text. */
export function errorMessage(error: unknown): string {
  if (typeof error === 'string') return error;
  if (error instanceof Error) return error.message;
  if (error && typeof error === 'object' && 'message' in error) {
    return String((error as { message: unknown }).message);
  }
  try {
    return JSON.stringify(error);
  } catch {
    return String(error);
  }
}
