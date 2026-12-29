<script setup lang="ts">
import { useToasts } from '@/composables/use-toasts';
import type { ToastType } from '@/types/types';

const { toasts, dismissToast } = useToasts();

const styles: Record<ToastType, string> = {
  success:
    'border-emerald-400/60 bg-emerald-50 text-emerald-900 dark:border-emerald-500/40 dark:bg-emerald-950/95 dark:text-emerald-100',
  error:
    'border-red-400/60 bg-red-50 text-red-900 dark:border-red-500/40 dark:bg-red-950/95 dark:text-red-100',
  warning:
    'border-amber-400/60 bg-amber-50 text-amber-900 dark:border-amber-500/40 dark:bg-amber-950/95 dark:text-amber-100',
  info: 'border-gray-300 bg-white text-gray-800 dark:border-gray-600 dark:bg-gray-800 dark:text-gray-100',
};

const icons: Record<ToastType, string> = {
  success: '✓',
  error: '✕',
  warning: '!',
  info: 'i',
};
</script>

<template>
  <div class="pointer-events-none fixed bottom-4 right-4 z-[200] flex w-80 max-w-[calc(100vw-2rem)] flex-col gap-2">
    <TransitionGroup
      enter-active-class="transition duration-200 ease-out"
      enter-from-class="opacity-0 translate-y-2"
      leave-active-class="transition duration-150 ease-in"
      leave-to-class="opacity-0 translate-x-4"
    >
      <div
        v-for="toast in toasts"
        :key="toast.id"
        class="pointer-events-auto flex items-start gap-2 rounded-lg border px-3 py-2 text-sm shadow-lg"
        :class="styles[toast.type]"
        role="status"
      >
        <span
          class="mt-0.5 inline-flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-black/5 text-xs font-bold dark:bg-white/10"
        >
          {{ icons[toast.type] }}
        </span>
        <span class="min-w-0 flex-1 break-words leading-snug">{{ toast.message }}</span>
        <button
          type="button"
          class="shrink-0 rounded px-1 text-xs opacity-60 hover:opacity-100"
          aria-label="Dismiss notification"
          @click="dismissToast(toast.id)"
        >
          ✕
        </button>
      </div>
    </TransitionGroup>
  </div>
</template>
