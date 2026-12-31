<script setup lang="ts">
import { nextTick, onBeforeUnmount, useTemplateRef, watch } from 'vue';

const props = withDefaults(
  defineProps<{
    open: boolean;
    title: string;
    maxWidth?: string;
    /** Render default Cancel / Confirm buttons when no footer slot is provided. */
    actions?: boolean;
    confirmLabel?: string;
    cancelLabel?: string;
    danger?: boolean;
    busy?: boolean;
  }>(),
  {
    maxWidth: 'max-w-md',
    actions: false,
    confirmLabel: 'Confirm',
    cancelLabel: 'Cancel',
    danger: false,
    busy: false,
  },
);

const emit = defineEmits<{ close: []; confirm: [] }>();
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
  if (props.busy) return;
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
    class="dialog-shell m-auto w-[calc(100vw-2rem)] rounded-lg border border-zinc-200 bg-white p-0 text-zinc-900 shadow-xl backdrop:bg-black/40 dark:border-zinc-800 dark:bg-zinc-950 dark:text-zinc-100"
    :class="maxWidth"
    @cancel="onCancel"
    @click="onBackdropClick"
  >
    <div class="flex max-h-[85vh] flex-col" @click.stop>
      <header class="flex items-center justify-between gap-4 border-b border-zinc-200 px-5 py-3 dark:border-zinc-800">
        <h3 class="text-sm font-medium">{{ title }}</h3>
        <button
          type="button"
          class="icon-btn -mr-1.5"
          aria-label="Close dialog"
          :disabled="busy"
          @click="requestClose"
        >
          ✕
        </button>
      </header>
      <div class="overflow-y-auto px-5 py-4 text-sm">
        <slot />
      </div>
      <footer
        v-if="$slots.footer || actions"
        class="flex flex-wrap items-center justify-end gap-1.5 border-t border-zinc-200 px-5 py-3 dark:border-zinc-800"
      >
        <slot name="footer">
          <button type="button" class="btn btn-ghost" :disabled="busy" @click="requestClose">
            {{ cancelLabel }}
          </button>
          <button
            type="button"
            class="btn"
            :class="danger ? 'bg-red-600 text-white hover:bg-red-500' : 'btn-primary'"
            :disabled="busy"
            @click="emit('confirm')"
          >
            {{ busy ? 'Working…' : confirmLabel }}
          </button>
        </slot>
      </footer>
    </div>
  </dialog>
</template>
