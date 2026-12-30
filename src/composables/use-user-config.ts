import { ref } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import type {
  AppConfig,
  CreateSteamEntryParams,
  CustomExecutable,
  RemoveSteamEntryResult,
  SteamEntryInfo,
  SteamLibrary,
} from '@/types';
import { errorMessage } from '@/lib/platform';

function emptyConfig(): AppConfig {
  return { custom_executables: {}, steam_entries: [], steam_library: null, virtual_gamepad: true };
}

function applyConfig(next: AppConfig | null | undefined): AppConfig {
  const config: AppConfig = {
    custom_executables: next?.custom_executables ?? {},
    steam_entries: next?.steam_entries ?? [],
    steam_library: next?.steam_library ?? null,
    virtual_gamepad: next?.virtual_gamepad ?? true,
  };
  state.config.value = config;
  return config;
}

const state = {
  config: ref<AppConfig>(emptyConfig()),
  isLoaded: ref(false),
  loadError: ref<string | null>(null),
};

/** Loads config.json (custom executables + Steam entries) once. */
async function loadConfig(force = false): Promise<AppConfig> {
  if (state.isLoaded.value && !force) return state.config.value;
  try {
    const next = await invoke<AppConfig>('get_app_config');
    state.loadError.value = null;
    state.isLoaded.value = true;
    return applyConfig(next);
  } catch (error) {
    state.loadError.value = errorMessage(error);
    if (!state.isLoaded.value) applyConfig(emptyConfig());
    throw error;
  }
}

async function saveCustomExecutable(
  appId: string,
  executable: CustomExecutable,
  previousName?: string,
): Promise<AppConfig> {
  const next = await invoke<AppConfig>('save_custom_executable', {
    app_id: appId,
    executable,
    previous_name: previousName ?? null,
  });
  return applyConfig(next);
}

async function deleteCustomExecutable(appId: string, name: string): Promise<AppConfig> {
  const next = await invoke<AppConfig>('delete_custom_executable', {
    app_id: appId,
    name,
  });
  return applyConfig(next);
}

async function detectSteamLibraries(): Promise<SteamLibrary[]> {
  return await invoke<SteamLibrary[]>('detect_steam_libraries');
}

async function rememberSteamLibrary(path: string): Promise<AppConfig> {
  const next = await invoke<AppConfig>('remember_steam_library', { path });
  return applyConfig(next);
}

async function createSteamDummy(params: CreateSteamEntryParams): Promise<SteamEntryInfo> {
  const entry = await invoke<SteamEntryInfo>('create_steam_dummy', { params });
  // The backend also updated steam_library in config.json; reload to stay in sync.
  await loadConfig(true).catch(() =>
    applyConfig({
      ...state.config.value,
      steam_entries: [
        ...state.config.value.steam_entries.filter((e) => e.app_id !== entry.app_id),
        entry,
      ],
      steam_library: entry.steamapps_path,
    }),
  );
  return entry;
}

async function removeSteamDummy(appId: string): Promise<string[]> {
  const result = await invoke<RemoveSteamEntryResult>('remove_steam_dummy', {
    app_id: appId,
  });
  applyConfig(result.config);
  return result.warnings ?? [];
}

export function useUserConfig() {
  return {
    config: state.config,
    isLoaded: state.isLoaded,
    loadError: state.loadError,
    loadConfig,
    saveCustomExecutable,
    deleteCustomExecutable,
    detectSteamLibraries,
    rememberSteamLibrary,
    createSteamDummy,
    removeSteamDummy,
  };
}
