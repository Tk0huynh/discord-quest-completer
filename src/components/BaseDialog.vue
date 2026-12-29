<script setup lang="ts">
import { nextTick, onBeforeUnmount, useTemplateRef, watch } from 'vue';

const props = withDefaults(
  defineProps<{
    open: boolean;
    title: string;
    maxWidth?: string;
  }>(),
  { maxWidth: 'max-w-lg' },
);

const emit = defineEmits<{ close: [] }>();
const dialogRef = useTemplateRef<HTMLDialogElement>('dialogRef');

watch(
  () => props.open,
  async (open) => {
    await nextTick();
    const el = dialogRef.value;
    if (!el) return;
    if (open) {
      if (!el.open) el.showModal();
    } else if (el.open) {
      el.close();
    }
  },
  { immediate: true },
);

function requestClose() {
  emit('close');
}

function onCancel(event: Event) {
  event.preventDefault();
  requestClose();
}

function onBackdropClick(event: MouseEvent) {
  if (event.target === dialogRef.value) requestClose();
}

onBeforeUnmount(() => {
  if (dialogRef.value?.open) dialogRef.value.close();
});
</script>

<template>
  <dialog
    ref="dialogRef"
    class="dialog-shell m-auto w-[calc(100vw-2rem)] rounded-xl border border-gray-200 bg-white p-0 text-gray-900 shadow-2xl backdrop:bg-black/60 backdrop:backdrop-blur-sm dark:border-gray-700 dark:bg-gray-800 dark:text-gray-100"
    :class="maxWidth"
    @cancel="onCancel"
    @click="onBackdropClick"
  >
    <div class="flex max-h-[85vh] flex-col" @click.stop>
      <header
        class="flex items-center justify-between gap-4 border-b border-gray-200 px-5 py-4 dark:border-gray-700"
      >
        <h3 class="text-lg font-semibold">{{ title }}</h3>
        <button
          type="button"
          class="rounded-md px-2 py-1 text-gray-400 transition-colors hover:bg-gray-100 hover:text-gray-700 dark:hover:bg-gray-700 dark:hover:text-gray-200"
          aria-label="Close dialog"
          @click="requestClose"
        >
          ✕
        </button>
      </header>
      <div class="overflow-y-auto px-5 py-4 text-sm">
        <slot />
      </div>
      <footer
        v-if="$slots.footer"
        class="flex flex-wrap items-center justify-end gap-2 border-t border-gray-200 px-5 py-3 dark:border-gray-700"
      >
        <slot name="footer" />
      </footer>
    </div>
  </dialog>
</template>
