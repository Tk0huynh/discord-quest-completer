<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import type { Game, Platform, SteamEntryInfo, SteamLibrary } from '@/types/types';
import BaseDialog from './BaseDialog.vue';
import {
  suggestExeName,
  suggestInstallDir,
  unifySlashes,
  validateRelativeExecutable,
} from '@/lib/executable-utils';
import { useUserConfig } from '@/composables/use-user-config';
import { pushToast } from '@/composables/use-toasts';
import { errorMessage } from '@/lib/runtime';
import { addLog } from '@/composables/app-state';

const props = defineProps<{
  open: boolean;
  game: Game | null;
  platform: Platform;
}>();

const emit = defineEmits<{ close: []; created: [entry: SteamEntryInfo] }>();

const {
  config,
  detectSteamLibraries,
  rememberSteamLibrary,
  createSteamDummy,
} = useUserConfig();

const libraries = ref<SteamLibrary[]>([]);
const librariesLoading = ref(false);
const librariesError = ref<string | null>(null);
const selectedLibrary = ref('');
const manualPath = ref('');
const useManualPath = ref(false);

const steamAppId = ref('');
const installDir = ref('');
const exeName = ref('');
const confirmed = ref(false);
const busy = ref(false);
const error = ref<string | null>(null);

const existingEntry = computed(() =>
  props.game ? config.value.steam_entries.find((entry) => entry.app_id === props.game?.id) : undefined,
);

const effectivePath = computed(() => {
  if (useManualPath.value || libraries.value.length === 0) return manualPath.value.trim();
  return selectedLibrary.value.trim();
});

const pathError = computed(() => {
  if (!effectivePath.value) return 'Select a detected Steam library or enter a steamapps folder path';
  return null;
});

const steamAppIdError = computed(() => {
  const value = steamAppId.value.trim();
  if (!value) return 'Enter the Steam AppID';
  if (!/^\d{1,10}$/.test(value) || /^0+$/.test(value)) {
    return 'Steam AppID must be a number between 1 and 9999999999';
  }
  return null;
});

const installDirError = computed(() => {
  const value = installDir.value.trim();
  if (!value) return 'Enter an install folder name';
  if (value.includes('/') || value.includes('\\')) return 'Folder name cannot contain slashes';
  if (value.length > 100) return 'Folder name is too long (max 100 characters)';
  if (value.toLowerCase() === 'common') return "Install folder cannot be named 'common'";
  return validateRelativeExecutable(value);
});

const exeError = computed(() => validateRelativeExecutable(exeName.value));

const canCreate = computed(
  () =>
    !busy.value &&
    confirmed.value &&
    !existingEntry.value &&
    !librariesLoading.value &&
    !pathError.value &&
    !steamAppIdError.value &&
    !installDirError.value &&
    !exeError.value,
);

const separator = computed(() => (effectivePath.value.includes('\\') || props.platform === 'win32' ? '\\' : '/'));

function joinDisplay(base: string, ...parts: string[]): string {
  const trimmed = base.replace(/[\\/]+$/, '');
  return [trimmed, ...parts].join(separator.value);
}

const previewAcfPath = computed(() =>
  joinDisplay(
    effectivePath.value || '<steamapps folder>',
    `appmanifest_${steamAppId.value.trim() || '<SteamAppID>'}.acf`,
  ),
);
const previewGameDir = computed(() =>
  joinDisplay(effectivePath.value || '<steamapps folder>', 'common', installDir.value.trim() || '<install folder>'),
);
const previewExePath = computed(() =>
  joinDisplay(
    previewGameDir.value,
    ...unifySlashes(exeName.value.trim() || '<executable>').split('/'),
  ),
);

async function refreshLibraries() {
  librariesLoading.value = true;
  librariesError.value = null;
  try {
    const detected = await detectSteamLibraries();
    libraries.value = detected;
    const remembered = config.value.steam_library ?? '';
    if (!manualPath.value && remembered) manualPath.value = remembered;
    const rememberedMatch = remembered
      ? detected.find((lib) => lib.steamapps_path.toLowerCase() === remembered.toLowerCase())
      : undefined;
    if (rememberedMatch) {
      selectedLibrary.value = rememberedMatch.steamapps_path;
    } else if (!selectedLibrary.value || !detected.some((lib) => lib.steamapps_path === selectedLibrary.value)) {
      selectedLibrary.value = detected[0]?.steamapps_path ?? '';
    }
    if (detected.length === 0) useManualPath.value = true;
  } catch (err) {
    librariesError.value = errorMessage(err);
    useManualPath.value = true;
  } finally {
    librariesLoading.value = false;
  }
}

function enableManualPath() {
  if (!useManualPath.value) {
    useManualPath.value = true;
    if (!manualPath.value) manualPath.value = selectedLibrary.value;
  }
}

function useDetected() {
  useManualPath.value = false;
}

watch(
  () => props.open,
  (open) => {
    if (!open || !props.game) return;
    steamAppId.value = '';
    installDir.value = suggestInstallDir(props.game.name);
    exeName.value = suggestExeName(props.game.name, props.game.executables, props.platform);
    confirmed.value = false;
    error.value = null;
    busy.value = false;
    librariesError.value = null;
    useManualPath.value = false;
    selectedLibrary.value = '';
    manualPath.value = config.value.steam_library ?? '';
    void refreshLibraries();
  },
);

async function submit() {
  if (!props.game || !canCreate.value || busy.value) return;
  const path = effectivePath.value;
  busy.value = true;
  error.value = null;
  try {
    await rememberSteamLibrary(path);
    const entry = await createSteamDummy({
      app_id: props.game.id,
      steam_app_id: steamAppId.value.trim(),
      game_name: props.game.name,
      install_dir: installDir.value.trim(),
      executable_name: unifySlashes(exeName.value),
      steamapps_path: path,
    });
    addLog(
      'info',
      `Steam dummy created for ${props.game.name} (Steam AppID ${entry.steam_app_id}) in ${entry.game_dir}.`,
    );
    pushToast('success', `Steam dummy created for ${props.game.name}.`, 4500);
    emit('created', entry);
    emit('close');
  } catch (err) {
    error.value = errorMessage(err);
    pushToast('error', `Steam setup failed: ${error.value}`, 6000);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <BaseDialog :open="open" title="Steam setup (opt-in)" max-width="max-w-xl" @close="emit('close')">
    <div v-if="existingEntry" class="space-y-3">
      <p
        class="rounded-lg border border-amber-300 bg-amber-50 px-3 py-2 text-sm text-amber-800 dark:border-amber-500/40 dark:bg-amber-500/10 dark:text-amber-200"
      >
        This game already has a Steam dummy (Steam AppID {{ existingEntry.steam_app_id }}, folder
        <span class="font-mono">{{ existingEntry.game_dir }}</span>). Remove it first to create a new one.
      </p>
      <div class="rounded-lg bg-gray-50 px-3 py-2 text-xs text-gray-600 dark:bg-gray-900/60 dark:text-gray-300">
        <div><span class="font-medium">Manifest:</span> <span class="break-all font-mono">{{ existingEntry.acf_path }}</span></div>
        <div class="mt-1"><span class="font-medium">Executable:</span> <span class="break-all font-mono">{{ existingEntry.executable_path }}</span></div>
      </div>
    </div>

    <form v-else class="space-y-4" @submit.prevent="submit">
      <div
        class="rounded-lg border border-amber-300 bg-amber-50 px-3 py-2.5 text-xs leading-relaxed text-amber-800 dark:border-amber-500/40 dark:bg-amber-500/10 dark:text-amber-200"
      >
        <p class="font-semibold">What Steam mode does</p>
        <p class="mt-1">
          Discord can detect games that are installed through Steam. This opt-in mode creates a dummy
          <span class="font-mono">appmanifest_&lt;SteamAppID&gt;.acf</span> in your Steam library and copies the
          dummy runner into <span class="font-mono">steamapps/common/&lt;folder&gt;</span>. Launch the dummy from
          this app afterwards. Everything created is tracked and can be removed here.
        </p>
        <p class="mt-1">
          Safety: existing manifests and game folders are never overwritten. If the real game is already
          installed in that library, pick another folder/AppID or skip Steam mode.
        </p>
      </div>

      <div v-if="game" class="rounded-lg bg-gray-50 px-3 py-2 text-xs text-gray-500 dark:bg-gray-900/60 dark:text-gray-400">
        Game: <span class="font-medium text-gray-700 dark:text-gray-200">{{ game.name }}</span>
        <span class="mx-1">·</span>
        Discord App ID: <span class="font-mono">{{ game.id }}</span>
      </div>

      <div>
        <div class="mb-1 flex items-center justify-between gap-2">
          <label for="steam-library" class="text-sm font-medium text-gray-700 dark:text-gray-200">
            Steam library (steamapps folder)
          </label>
          <button
            type="button"
            class="rounded px-1.5 py-0.5 text-xs text-indigo-600 transition-colors hover:bg-indigo-50 disabled:opacity-50 dark:text-indigo-400 dark:hover:bg-indigo-500/10"
            :disabled="librariesLoading"
            @click="refreshLibraries"
          >
            {{ librariesLoading ? 'Detecting…' : 'Detect libraries' }}
          </button>
        </div>

        <template v-if="libraries.length > 0 && !useManualPath">
          <select
            id="steam-library"
            v-model="selectedLibrary"
            class="w-full rounded-lg border border-gray-300 bg-white px-3 py-2 text-sm text-gray-800 outline-none transition focus:border-indigo-500 focus:ring-2 focus:ring-indigo-500/30 dark:border-gray-600 dark:bg-gray-700 dark:text-white"
          >
            <option v-for="library in libraries" :key="library.steamapps_path" :value="library.steamapps_path">
              {{ library.steamapps_path }} ({{ library.source }})
            </option>
          </select>
          <button
            type="button"
            class="mt-1 text-xs text-gray-500 underline-offset-2 hover:underline dark:text-gray-400"
            @click="enableManualPath"
          >
            Enter a different steamapps path manually
          </button>
        </template>

        <template v-else>
          <input
            id="steam-library"
            v-model="manualPath"
            type="text"
            autocomplete="off"
            spellcheck="false"
            placeholder="C:\Program Files (x86)\Steam\steamapps"
            class="w-full rounded-lg border border-gray-300 bg-white px-3 py-2 font-mono text-sm text-gray-800 outline-none transition focus:border-indigo-500 focus:ring-2 focus:ring-indigo-500/30 dark:border-gray-600 dark:bg-gray-700 dark:text-white"
          />
          <div class="mt-1 flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-gray-500 dark:text-gray-400">
            <span>Folder must end with <span class="font-mono">steamapps</span> and already exist.</span>
            <button
              v-if="libraries.length > 0"
              type="button"
              class="text-indigo-600 underline-offset-2 hover:underline dark:text-indigo-400"
              @click="useDetected"
            >
              Use detected library
            </button>
          </div>
        </template>

        <p v-if="librariesError" class="mt-1 text-xs text-amber-600 dark:text-amber-400">
          Auto-detection failed: {{ librariesError }}
        </p>
        <p v-else-if="!librariesLoading && libraries.length === 0 && !librariesError" class="mt-1 text-xs text-amber-600 dark:text-amber-400">
          No Steam library was detected automatically. Enter the path to your <span class="font-mono">steamapps</span> folder manually.
        </p>
      </div>

      <div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
        <div>
          <label for="steam-app-id" class="mb-1 block text-sm font-medium text-gray-700 dark:text-gray-200">
            Steam AppID
          </label>
          <input
            id="steam-app-id"
            v-model="steamAppId"
            type="text"
            inputmode="numeric"
            autocomplete="off"
            placeholder="e.g. 1234560"
            class="w-full rounded-lg border border-gray-300 bg-white px-3 py-2 font-mono text-sm text-gray-800 outline-none transition focus:border-indigo-500 focus:ring-2 focus:ring-indigo-500/30 dark:border-gray-600 dark:bg-gray-700 dark:text-white"
          />
          <p class="mt-1 text-xs text-gray-500 dark:text-gray-400">
            Found in the Steam store URL: <span class="font-mono">store.steampowered.com/app/&lt;AppID&gt;</span>
          </p>
        </div>

        <div>
          <label for="steam-install-dir" class="mb-1 block text-sm font-medium text-gray-700 dark:text-gray-200">
            Install folder
          </label>
          <input
            id="steam-install-dir"
            v-model="installDir"
            type="text"
            autocomplete="off"
            spellcheck="false"
            placeholder="Game folder name"
            class="w-full rounded-lg border border-gray-300 bg-white px-3 py-2 font-mono text-sm text-gray-800 outline-none transition focus:border-indigo-500 focus:ring-2 focus:ring-indigo-500/30 dark:border-gray-600 dark:bg-gray-700 dark:text-white"
          />
          <p class="mt-1 text-xs text-gray-500 dark:text-gray-400">
            Must match the folder name Steam would use (<span class="font-mono">steamapps/common/&lt;folder&gt;</span>).
          </p>
        </div>
      </div>

      <div>
        <label for="steam-exe-name" class="mb-1 block text-sm font-medium text-gray-700 dark:text-gray-200">
          Executable name or relative path
        </label>
        <input
          id="steam-exe-name"
          v-model="exeName"
          type="text"
          autocomplete="off"
          spellcheck="false"
          placeholder="Game.exe or Binaries/Win64/Game.exe"
          class="w-full rounded-lg border border-gray-300 bg-white px-3 py-2 font-mono text-sm text-gray-800 outline-none transition focus:border-indigo-500 focus:ring-2 focus:ring-indigo-500/30 dark:border-gray-600 dark:bg-gray-700 dark:text-white"
        />
        <p class="mt-1 text-xs text-gray-500 dark:text-gray-400">
          Relative to the install folder. Must match the executable name Discord expects for this game.
        </p>
      </div>

      <div class="rounded-lg border border-gray-200 bg-gray-50 px-3 py-2.5 text-xs dark:border-gray-700 dark:bg-gray-900/60">
        <p class="mb-1 font-semibold text-gray-700 dark:text-gray-200">Files that will be created</p>
        <div class="space-y-1 text-gray-600 dark:text-gray-300">
          <div class="break-all"><span class="text-gray-400">Manifest:</span> <span class="font-mono">{{ previewAcfPath }}</span></div>
          <div class="break-all"><span class="text-gray-400">Game folder:</span> <span class="font-mono">{{ previewGameDir }}</span></div>
          <div class="break-all"><span class="text-gray-400">Executable:</span> <span class="font-mono">{{ previewExePath }}</span></div>
        </div>
      </div>

      <label class="flex cursor-pointer items-start gap-2.5 text-sm text-gray-700 dark:text-gray-200">
        <input v-model="confirmed" type="checkbox" class="mt-0.5 h-4 w-4 rounded border-gray-300 accent-indigo-600" />
        <span>
          I understand these files are written into my Steam library, and I want to create the dummy for this game.
        </span>
      </label>

      <p
        v-if="error"
        class="rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700 dark:border-red-500/40 dark:bg-red-500/10 dark:text-red-300"
        role="alert"
      >
        {{ error }}
      </p>
    </form>

    <template #footer>
      <button
        type="button"
        class="rounded-lg border border-gray-300 px-4 py-2 text-gray-600 transition-colors hover:bg-gray-100 disabled:opacity-50 dark:border-gray-600 dark:text-gray-300 dark:hover:bg-gray-700"
        :disabled="busy"
        @click="emit('close')"
      >
        {{ existingEntry ? 'Close' : 'Cancel' }}
      </button>
      <button
        v-if="!existingEntry"
        type="button"
        class="rounded-lg bg-indigo-600 px-4 py-2 font-medium text-white transition-colors hover:bg-indigo-700 disabled:cursor-not-allowed disabled:opacity-50"
        :disabled="!canCreate"
        :title="!confirmed ? 'Tick the confirmation checkbox first' : undefined"
        @click="submit"
      >
        {{ busy ? 'Creating…' : 'Create Steam dummy' }}
      </button>
    </template>
  </BaseDialog>
</template>
