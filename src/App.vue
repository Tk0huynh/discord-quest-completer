<script setup lang="ts">
import { onMounted } from 'vue';
import { APP_VERSION } from '@/lib/platform';
import {
  Pages,
  initTheme,
  useGlobalState,
  useTheme,
} from '@/composables/app-state';
import { useDiscordClient, useDiscordRpc } from '@/composables/use-discord';
import { useRunningProcesses } from '@/composables/use-running-processes';
import AppIcon from '@/components/AppIcon.vue';
import ToastHost from '@/components/ToastHost.vue';
import HomeView from '@/pages/HomeView.vue';
import Playground from '@/pages/Playground.vue';

const { page, setPage } = useGlobalState();
const { isDark, toggleTheme } = useTheme();
const { initProcessListeners } = useRunningProcesses();
const { initRpcListeners } = useDiscordRpc();
const { initDiscordClientWatcher } = useDiscordClient();

const navItems = [
  { id: Pages.HOME, label: 'Home' },
  { id: Pages.PLAYGROUND, label: 'Playground' },
] as const;

onMounted(() => {
  initTheme();
  void initProcessListeners();
  void initRpcListeners();
  initDiscordClientWatcher();
});
</script>

<template>
  <div class="flex h-dvh flex-col overflow-hidden bg-gray-100 dark:bg-gray-900">
    <header class="bg-white shadow-md dark:bg-gray-800">
      <div class="container mx-auto flex items-center justify-between gap-4 px-4 py-3">
        <div class="flex min-w-0 items-center gap-2">
          <img src="/logo.svg" alt="Logo" class="h-8 w-8 shrink-0" />
          <div class="min-w-0">
            <h2 class="truncate text-lg font-bold leading-tight text-gray-900 dark:text-white">
              Discord Quest Completer
            </h2>
            <p class="text-[11px] leading-tight text-gray-500 dark:text-gray-400">
              v{{ APP_VERSION }} · fork by Tk0huynh
            </p>
          </div>
        </div>

        <nav class="flex items-center gap-1 sm:gap-2">
          <button
            v-for="item in navItems"
            :key="item.id"
            type="button"
            class="rounded-md px-3 py-1.5 text-sm font-medium transition-colors"
            :class="
              page === item.id
                ? 'bg-indigo-50 text-indigo-600 dark:bg-indigo-500/15 dark:text-indigo-300'
                : 'text-gray-700 hover:bg-gray-100 hover:text-indigo-600 dark:text-gray-300 dark:hover:bg-gray-700/60 dark:hover:text-indigo-400'
            "
            @click="setPage(item.id)"
          >
            {{ item.label }}
          </button>

          <button
            type="button"
            class="ml-1 rounded-md border border-gray-200 p-1.5 text-gray-500 transition-colors hover:bg-gray-100 hover:text-gray-800 dark:border-gray-600 dark:text-gray-300 dark:hover:bg-gray-700 dark:hover:text-white"
            :title="isDark ? 'Switch to light theme' : 'Switch to dark theme'"
            :aria-label="isDark ? 'Switch to light theme' : 'Switch to dark theme'"
            @click="toggleTheme"
          >
            <svg v-if="isDark" xmlns="http://www.w3.org/2000/svg" class="h-4 w-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
              <circle cx="12" cy="12" r="4" />
              <path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M4.93 19.07l1.41-1.41M17.66 6.34l1.41-1.41" />
            </svg>
            <svg v-else xmlns="http://www.w3.org/2000/svg" class="h-4 w-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
              <path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z" />
            </svg>
          </button>
        </nav>
      </div>
    </header>

    <main class="flex-grow overflow-y-auto">
      <HomeView v-show="page === Pages.HOME" />
      <Playground v-show="page === Pages.PLAYGROUND" />
    </main>

    <footer class="mt-auto border-t border-gray-200 bg-white dark:border-gray-700 dark:bg-gray-800">
      <div class="container mx-auto flex flex-wrap items-center justify-center gap-x-2 gap-y-1 px-4 py-2.5 text-center text-xs text-gray-600 dark:text-gray-400">
        <span>&copy; 2026 Discord Quest Completer</span>
        <span class="hidden sm:inline">·</span>
        <span>
          Built with
          <AppIcon name="rust" class="mx-0.5 inline-block h-3.5 w-3.5 text-red-200 dark:text-white" />
          Rust and
          <AppIcon name="vue" class="mx-0.5 inline-block h-3.5 w-3.5 text-[#4FC08D]" />
          Vue.js
        </span>
        <span class="hidden sm:inline">·</span>
        <span>Not affiliated with Discord</span>
      </div>
    </footer>
  </div>
  <ToastHost />
</template>
