<script setup lang="ts">
withDefaults(
  defineProps<{
    tone?: 'gray' | 'green' | 'amber' | 'red' | 'indigo' | 'blue';
    dot?: boolean;
    pulse?: boolean;
  }>(),
  { tone: 'gray', dot: false, pulse: false },
);

const dots: Record<string, string> = {
  gray: 'bg-zinc-400 dark:bg-zinc-500',
  green: 'bg-emerald-500',
  amber: 'bg-amber-500',
  red: 'bg-red-500',
  indigo: 'bg-zinc-400 dark:bg-zinc-500',
  blue: 'bg-zinc-400 dark:bg-zinc-500',
};
</script>

<template>
  <span
    class="inline-flex items-center gap-1.5 whitespace-nowrap text-[11px] leading-none text-zinc-500 dark:text-zinc-400"
  >
    <span
      v-if="dot"
      class="inline-block h-1.5 w-1.5 shrink-0 rounded-full"
      :class="[dots[tone], pulse ? 'animate-pulse' : '']"
    ></span>
    <slot />
  </span>
</template>
