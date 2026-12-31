<script setup lang="ts">
import { onMounted } from 'vue';
import { APP_VERSION } from '@/lib/platform';
import { Pages, initTheme, useGlobalState, useTheme } from '@/composables/app-state';
import { useDiscordClient, useDiscordRpc } from '@/composables/use-discord';
import { useRunningProcesses } from '@/composables/use-running-processes';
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
  <div
    class="flex h-dvh flex-col overflow-hidden bg-white text-zinc-900 dark:bg-zinc-950 dark:text-zinc-100"
  >
    <header class="shrink-0 border-b border-zinc-200/80 dark:border-zinc-800/80">
      <div class="mx-auto flex h-12 w-full max-w-3xl items-center justify-between gap-4 px-5">
        <div class="flex min-w-0 items-center gap-2" :title="`v${APP_VERSION} · fork by Tk0huynh`">
          <img src="/logo.svg" alt="" class="h-4 w-4 shrink-0 grayscale dark:brightness-0 dark:invert" />
          <span class="truncate text-sm font-medium tracking-tight">Discord Quest Completer</span>
        </div>

        <nav class="flex items-center gap-0.5">
          <button
            v-for="item in navItems"
            :key="item.id"
            type="button"
            class="cursor-pointer rounded-md px-2 py-1 text-xs transition-colors"
            :class="
              page === item.id
                ? 'font-medium text-zinc-900 dark:text-zinc-100'
                : 'text-zinc-400 hover:text-zinc-700 dark:text-zinc-500 dark:hover:text-zinc-300'
            "
            @click="setPage(item.id)"
          >
            {{ item.label }}
          </button>

          <button
            type="button"
            class="icon-btn ml-1"
            :title="isDark ? 'Switch to light theme' : 'Switch to dark theme'"
            :aria-label="isDark ? 'Switch to light theme' : 'Switch to dark theme'"
            @click="toggleTheme"
          >
            <svg
              v-if="isDark"
              xmlns="http://www.w3.org/2000/svg"
              class="h-3.5 w-3.5"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="1.75"
              stroke-linecap="round"
              stroke-linejoin="round"
            >
              <circle cx="12" cy="12" r="4" />
              <path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M4.93 19.07l1.41-1.41M17.66 6.34l1.41-1.41" />
            </svg>
            <svg
              v-else
              xmlns="http://www.w3.org/2000/svg"
              class="h-3.5 w-3.5"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="1.75"
              stroke-linecap="round"
              stroke-linejoin="round"
            >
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
  </div>
  <ToastHost />
</template>
