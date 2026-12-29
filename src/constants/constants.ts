export const EXECUTABLE_OS = {
    WINDOWS: 'win32',
    DARWIN: 'darwin',
    LINUX: 'linux',
    ANDROID: 'android',
    IOS: 'ios',
} as const;

export const APP_VERSION = '26.12.28';

// Helper to get current OS
export function getCurrentOS(): string {
    const platform = String(
        (window as any).__TAURI_INTERNALS__?.platform || navigator.platform || navigator.userAgent || ''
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
