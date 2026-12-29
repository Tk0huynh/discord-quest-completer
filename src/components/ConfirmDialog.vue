<script setup lang="ts">
import BaseDialog from './BaseDialog.vue';

withDefaults(
  defineProps<{
    open: boolean;
    title: string;
    confirmLabel?: string;
    cancelLabel?: string;
    danger?: boolean;
    busy?: boolean;
  }>(),
  {
    confirmLabel: 'Confirm',
    cancelLabel: 'Cancel',
    danger: false,
    busy: false,
  },
);

const emit = defineEmits<{ confirm: []; close: [] }>();
</script>

<template>
  <BaseDialog :open="open" :title="title" max-width="max-w-md" @close="emit('close')">
    <div class="space-y-2 leading-relaxed text-gray-600 dark:text-gray-300">
      <slot />
    </div>
    <template #footer>
      <button
        type="button"
        class="rounded-lg border border-gray-300 px-4 py-2 text-gray-600 transition-colors hover:bg-gray-100 disabled:opacity-50 dark:border-gray-600 dark:text-gray-300 dark:hover:bg-gray-700"
        :disabled="busy"
        @click="emit('close')"
      >
        {{ cancelLabel }}
      </button>
      <button
        type="button"
        class="rounded-lg px-4 py-2 font-medium text-white transition-colors disabled:cursor-not-allowed disabled:opacity-60"
        :class="danger ? 'bg-red-600 hover:bg-red-700' : 'bg-indigo-600 hover:bg-indigo-700'"
        :disabled="busy"
        @click="emit('confirm')"
      >
        {{ busy ? 'Working…' : confirmLabel }}
      </button>
    </template>
  </BaseDialog>
</template>
