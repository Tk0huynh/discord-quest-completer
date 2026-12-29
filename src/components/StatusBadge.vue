<script setup lang="ts">
withDefaults(
  defineProps<{
    tone?: 'gray' | 'green' | 'amber' | 'red' | 'indigo' | 'blue';
    dot?: boolean;
    pulse?: boolean;
  }>(),
  { tone: 'gray', dot: false, pulse: false },
);

const tones: Record<string, string> = {
  gray: 'bg-gray-100 text-gray-600 dark:bg-gray-700/70 dark:text-gray-300',
  green: 'bg-emerald-100 text-emerald-700 dark:bg-emerald-500/15 dark:text-emerald-300',
  amber: 'bg-amber-100 text-amber-800 dark:bg-amber-500/15 dark:text-amber-300',
  red: 'bg-red-100 text-red-700 dark:bg-red-500/15 dark:text-red-300',
  indigo: 'bg-indigo-100 text-indigo-700 dark:bg-indigo-500/15 dark:text-indigo-300',
  blue: 'bg-blue-100 text-blue-700 dark:bg-blue-500/15 dark:text-blue-300',
};

const dots: Record<string, string> = {
  gray: 'bg-gray-400',
  green: 'bg-emerald-500',
  amber: 'bg-amber-500',
  red: 'bg-red-500',
  indigo: 'bg-indigo-500',
  blue: 'bg-blue-500',
};
</script>

<template>
  <span
    class="inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[11px] font-medium leading-tight whitespace-nowrap"
    :class="tones[tone]"
  >
    <span
      v-if="dot"
      class="inline-block h-1.5 w-1.5 rounded-full"
      :class="[dots[tone], pulse ? 'animate-pulse' : '']"
    ></span>
    <slot />
  </span>
</template>
