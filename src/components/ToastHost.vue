<script setup lang="ts">
import { useToasts } from '@/composables/app-state';
import type { ToastType } from '@/types';

const { toasts, dismissToast } = useToasts();

const dots: Record<ToastType, string> = {
  success: 'bg-emerald-500',
  error: 'bg-red-500',
  warning: 'bg-amber-500',
  info: 'bg-zinc-400',
};
</script>

<template>
  <div
    class="pointer-events-none fixed bottom-4 right-4 z-[200] flex w-72 max-w-[calc(100vw-2rem)] flex-col gap-1.5"
  >
    <TransitionGroup
      enter-active-class="transition duration-150 ease-out"
      enter-from-class="opacity-0 translate-y-1"
      leave-active-class="transition duration-100 ease-in"
      leave-to-class="opacity-0"
    >
      <div
        v-for="toast in toasts"
        :key="toast.id"
        class="pointer-events-auto flex items-start gap-2 rounded-md border border-zinc-200 bg-white px-3 py-2 text-xs shadow-sm dark:border-zinc-800 dark:bg-zinc-900"
        role="status"
      >
        <span
          class="mt-1 inline-block h-1.5 w-1.5 shrink-0 rounded-full"
          :class="dots[toast.type]"
        ></span>
        <span class="min-w-0 flex-1 break-words leading-relaxed text-zinc-700 dark:text-zinc-300">
          {{ toast.message }}
        </span>
        <button
          type="button"
          class="shrink-0 cursor-pointer text-zinc-400 transition-colors hover:text-zinc-900 dark:hover:text-zinc-100"
          aria-label="Dismiss notification"
          @click="dismissToast(toast.id)"
        >
          ✕
        </button>
      </div>
    </TransitionGroup>
  </div>
</template>
