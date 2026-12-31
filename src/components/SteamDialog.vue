<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import type { Game, Platform, SteamEntryInfo, SteamLibrary } from '@/types';
import AppDialog from './AppDialog.vue';
import {
  suggestExeName,
  suggestInstallDir,
  unifySlashes,
  validateRelativeExecutable,
} from '@/lib/executable-utils';
import { useUserConfig } from '@/composables/use-user-config';
import { pushToast } from '@/composables/app-state';
import { errorMessage } from '@/lib/platform';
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
  <AppDialog :open="open" title="Steam setup" max-width="max-w-lg" @close="emit('close')">
    <div v-if="existingEntry" class="space-y-3 text-xs leading-relaxed">
      <p class="alert-warn">
        This game already has a Steam dummy (AppID {{ existingEntry.steam_app_id }}, folder
        <span class="font-mono">{{ existingEntry.game_dir }}</span>). Remove it first to create a new one.
      </p>
      <div class="space-y-1 break-all font-mono text-[11px] text-zinc-500 dark:text-zinc-400">
        <div>{{ existingEntry.acf_path }}</div>
        <div>{{ existingEntry.executable_path }}</div>
      </div>
    </div>

    <form v-else class="space-y-4" @submit.prevent="submit">
      <p class="text-[11px] leading-relaxed text-zinc-500 dark:text-zinc-400">
        Creates a dummy <span class="font-mono">appmanifest_&lt;SteamAppID&gt;.acf</span> and copies the dummy runner
        into <span class="font-mono">steamapps/common/&lt;folder&gt;</span>. Existing manifests and game folders are
        never overwritten. Everything created can be removed here.
      </p>

      <p v-if="game" class="text-[11px] text-zinc-400 dark:text-zinc-500">
        {{ game.name }} · <span class="font-mono">Discord App ID {{ game.id }}</span>
      </p>

      <div>
        <div class="mb-1 flex items-center justify-between gap-2">
          <label for="steam-library" class="label mb-0">Steam library (steamapps folder)</label>
          <button
            type="button"
            class="link"
            :disabled="librariesLoading"
            @click="refreshLibraries"
          >
            {{ librariesLoading ? 'Detecting…' : 'Detect' }}
          </button>
        </div>

        <template v-if="libraries.length > 0 && !useManualPath">
          <select id="steam-library" v-model="selectedLibrary" class="input">
            <option v-for="library in libraries" :key="library.steamapps_path" :value="library.steamapps_path">
              {{ library.steamapps_path }} ({{ library.source }})
            </option>
          </select>
          <button
            type="button"
            class="link mt-1.5 inline-block"
            @click="enableManualPath"
          >
            Enter a path manually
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
            class="input font-mono"
          />
          <div class="mt-1.5 flex flex-wrap items-center gap-x-3 gap-y-1 text-[11px] text-zinc-400 dark:text-zinc-500">
            <span>Must end with <span class="font-mono">steamapps</span> and already exist.</span>
            <button v-if="libraries.length > 0" type="button" class="link" @click="useDetected">
              Use detected library
            </button>
          </div>
        </template>

        <p v-if="librariesError" class="alert-warn mt-1.5">Auto-detection failed: {{ librariesError }}</p>
        <p
          v-else-if="!librariesLoading && libraries.length === 0 && !librariesError"
          class="alert-warn mt-1.5"
        >
          No Steam library detected. Enter the <span class="font-mono">steamapps</span> path manually.
        </p>
      </div>

      <div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
        <div>
          <label for="steam-app-id" class="label">Steam AppID</label>
          <input
            id="steam-app-id"
            v-model="steamAppId"
            type="text"
            inputmode="numeric"
            autocomplete="off"
            placeholder="e.g. 1234560"
            class="input font-mono"
          />
          <p class="mt-1.5 text-[11px] text-zinc-400 dark:text-zinc-500">
            From <span class="font-mono">store.steampowered.com/app/&lt;AppID&gt;</span>
          </p>
        </div>

        <div>
          <label for="steam-install-dir" class="label">Install folder</label>
          <input
            id="steam-install-dir"
            v-model="installDir"
            type="text"
            autocomplete="off"
            spellcheck="false"
            placeholder="Game folder name"
            class="input font-mono"
          />
          <p class="mt-1.5 text-[11px] text-zinc-400 dark:text-zinc-500">
            Folder name under <span class="font-mono">steamapps/common/</span>
          </p>
        </div>
      </div>

      <div>
        <label for="steam-exe-name" class="label">Executable name or relative path</label>
        <input
          id="steam-exe-name"
          v-model="exeName"
          type="text"
          autocomplete="off"
          spellcheck="false"
          placeholder="Game.exe or Binaries/Win64/Game.exe"
          class="input font-mono"
        />
        <p class="mt-1.5 text-[11px] text-zinc-400 dark:text-zinc-500">
          Relative to the install folder. Must match the executable name Discord expects.
        </p>
      </div>

      <div class="space-y-1 rounded-md border border-zinc-200 px-3 py-2 font-mono text-[11px] text-zinc-500 dark:border-zinc-800 dark:text-zinc-400">
        <p class="font-sans text-[10px] font-medium uppercase tracking-[0.12em] text-zinc-400 dark:text-zinc-500">
          Files that will be created
        </p>
        <div class="break-all">{{ previewAcfPath }}</div>
        <div class="break-all">{{ previewGameDir }}</div>
        <div class="break-all">{{ previewExePath }}</div>
      </div>

      <label class="flex cursor-pointer items-start gap-2.5 text-xs leading-relaxed text-zinc-600 dark:text-zinc-300">
        <input v-model="confirmed" type="checkbox" class="mt-0.5 h-3.5 w-3.5 accent-zinc-900 dark:accent-zinc-100" />
        <span>I understand these files are written into my Steam library and want to create the dummy for this game.</span>
      </label>

      <p v-if="error" class="alert-error" role="alert">{{ error }}</p>
    </form>

    <template #footer>
      <button type="button" class="btn btn-ghost" :disabled="busy" @click="emit('close')">
        {{ existingEntry ? 'Close' : 'Cancel' }}
      </button>
      <button
        v-if="!existingEntry"
        type="button"
        class="btn btn-primary"
        :disabled="!canCreate"
        :title="!confirmed ? 'Tick the confirmation checkbox first' : undefined"
        @click="submit"
      >
        {{ busy ? 'Creating…' : 'Create Steam dummy' }}
      </button>
    </template>
  </AppDialog>
</template>
