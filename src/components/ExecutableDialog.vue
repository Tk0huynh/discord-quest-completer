<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import type { Game, GameExecutable, Platform } from '@/types';
import AppDialog from './AppDialog.vue';
import { suggestExeName, unifySlashes, validateRelativeExecutable } from '@/lib/executable-utils';
import { useUserConfig } from '@/composables/use-user-config';
import { pushToast } from '@/composables/app-state';
import { errorMessage } from '@/lib/platform';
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
  <AppDialog :open="open" :title="title" max-width="max-w-md" @close="emit('close')">
    <form class="space-y-4" @submit.prevent="submit">
      <p v-if="game" class="text-[11px] text-zinc-400 dark:text-zinc-500">
        {{ game.name }} · <span class="font-mono">App ID {{ game.id }}</span> ·
        <span class="font-mono">{{ platform }}</span>
      </p>

      <div>
        <label for="manual-exe-name" class="label">Executable name or relative path</label>
        <input
          id="manual-exe-name"
          v-model="name"
          type="text"
          autocomplete="off"
          spellcheck="false"
          placeholder="Game.exe or Binaries/Win64/Game.exe"
          class="input font-mono"
        />
        <p class="mt-1.5 text-[11px] leading-relaxed text-zinc-400 dark:text-zinc-500">
          Relative to the dummy game folder. Subfolders are allowed; absolute paths and <code>..</code> are rejected.
        </p>
      </div>

      <div>
        <label for="manual-exe-label" class="label">
          Display label <span class="font-normal text-zinc-400 dark:text-zinc-600">(optional)</span>
        </label>
        <input
          id="manual-exe-label"
          v-model="label"
          type="text"
          maxlength="80"
          autocomplete="off"
          placeholder="e.g. Steam version"
          class="input"
        />
      </div>

      <p v-if="error" class="alert-error" role="alert">{{ error }}</p>
    </form>

    <template #footer>
      <button type="button" class="btn btn-ghost" :disabled="saving" @click="emit('close')">
        Cancel
      </button>
      <button type="button" class="btn btn-primary" :disabled="saving" @click="submit">
        {{ saving ? 'Saving…' : isEditing ? 'Save changes' : 'Add executable' }}
      </button>
    </template>
  </AppDialog>
</template>
