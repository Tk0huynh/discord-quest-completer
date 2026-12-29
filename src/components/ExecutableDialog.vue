<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import type { Game, GameExecutable, Platform } from '@/types/types';
import BaseDialog from './BaseDialog.vue';
import { suggestExeName, unifySlashes, validateRelativeExecutable } from '@/lib/executable-utils';
import { useUserConfig } from '@/composables/use-user-config';
import { pushToast } from '@/composables/use-toasts';
import { errorMessage } from '@/lib/runtime';
import { addLog } from '@/composables/app-state';

const props = defineProps<{
  open: boolean;
  game: Game | null;
  platform: Platform;
  editing?: GameExecutable | null;
}>();

const emit = defineEmits<{ close: []; saved: [] }>();

const { saveCustomExecutable } = useUserConfig();

const name = ref('');
const label = ref('');
const error = ref<string | null>(null);
const saving = ref(false);

const isEditing = computed(() => props.editing?.origin === 'manual');
const title = computed(() => (isEditing.value ? 'Edit manual executable' : 'Add manual executable'));

watch(
  () => props.open,
  (open) => {
    if (!open || !props.game) return;
    if (isEditing.value && props.editing) {
      name.value = props.editing.name;
      label.value = props.editing.label ?? '';
    } else {
      name.value = suggestExeName(props.game.name, props.game.executables, props.platform);
      label.value = '';
    }
    error.value = null;
    saving.value = false;
  },
);

async function submit() {
  if (!props.game || saving.value) return;
  const validationError = validateRelativeExecutable(name.value);
  if (validationError) {
    error.value = validationError;
    return;
  }
  const normalizedName = unifySlashes(name.value);
  const normalizedLabel = label.value.trim();
  error.value = null;
  saving.value = true;
  try {
    await saveCustomExecutable(
      props.game.id,
      {
        name: normalizedName,
        os: props.platform,
        label: normalizedLabel ? normalizedLabel : null,
      },
      isEditing.value ? props.editing?.name : undefined,
    );
    addLog('info', `${isEditing.value ? 'Updated' : 'Added'} manual executable "${normalizedName}" for ${props.game.name}.`);
    pushToast('success', `${isEditing.value ? 'Updated' : 'Added'} manual executable for ${props.game.name}.`);
    emit('saved');
    emit('close');
  } catch (err) {
    error.value = errorMessage(err);
  } finally {
    saving.value = false;
  }
}
</script>

<template>
  <BaseDialog :open="open" :title="title" max-width="max-w-lg" @close="emit('close')">
    <form class="space-y-4" @submit.prevent="submit">
      <div v-if="game" class="rounded-lg bg-gray-50 px-3 py-2 text-xs text-gray-500 dark:bg-gray-900/60 dark:text-gray-400">
        Game: <span class="font-medium text-gray-700 dark:text-gray-200">{{ game.name }}</span>
        <span class="mx-1">·</span>
        App ID: <span class="font-mono">{{ game.id }}</span>
        <span class="mx-1">·</span>
        Platform: <span class="font-mono">{{ platform }}</span>
      </div>

      <div>
        <label for="manual-exe-name" class="mb-1 block text-sm font-medium text-gray-700 dark:text-gray-200">
          Executable name or relative path
        </label>
        <input
          id="manual-exe-name"
          v-model="name"
          type="text"
          autocomplete="off"
          spellcheck="false"
          placeholder="Game.exe or Binaries/Win64/Game.exe"
          class="w-full rounded-lg border border-gray-300 bg-white px-3 py-2 font-mono text-sm text-gray-800 outline-none transition focus:border-indigo-500 focus:ring-2 focus:ring-indigo-500/30 dark:border-gray-600 dark:bg-gray-700 dark:text-white"
        />
        <p class="mt-1.5 text-xs leading-relaxed text-gray-500 dark:text-gray-400">
          Relative to the dummy game folder. Discord only checks the executable path/name, so the real
          file does not need to exist. Subfolders are allowed; absolute paths and <code>..</code> are rejected.
        </p>
      </div>

      <div>
        <label for="manual-exe-label" class="mb-1 block text-sm font-medium text-gray-700 dark:text-gray-200">
          Display label <span class="font-normal text-gray-400">(optional)</span>
        </label>
        <input
          id="manual-exe-label"
          v-model="label"
          type="text"
          maxlength="80"
          autocomplete="off"
          placeholder="e.g. Steam version"
          class="w-full rounded-lg border border-gray-300 bg-white px-3 py-2 text-sm text-gray-800 outline-none transition focus:border-indigo-500 focus:ring-2 focus:ring-indigo-500/30 dark:border-gray-600 dark:bg-gray-700 dark:text-white"
        />
      </div>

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
        :disabled="saving"
        @click="emit('close')"
      >
        Cancel
      </button>
      <button
        type="button"
        class="rounded-lg bg-indigo-600 px-4 py-2 font-medium text-white transition-colors hover:bg-indigo-700 disabled:cursor-not-allowed disabled:opacity-60"
        :disabled="saving"
        @click="submit"
      >
        {{ saving ? 'Saving…' : isEditing ? 'Save changes' : 'Add executable' }}
      </button>
    </template>
  </BaseDialog>
</template>
