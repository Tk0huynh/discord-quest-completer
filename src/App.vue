<script setup lang="ts">
import { onMounted } from 'vue';
import MainLayout from './components/MainLayout.vue';
import ToastHost from './components/ToastHost.vue';
import { Pages, useGlobalState } from './composables/app-state';
import { initTheme } from './composables/use-theme';
import { useRunningProcesses } from './composables/use-running-processes';
import { useDiscordRpc } from './composables/use-discord-rpc';
import { useDiscordClient } from './composables/use-discord-client';
import HomeView from './pages/HomeView.vue';
import Playground from './pages/Playground.vue';

const { page } = useGlobalState();
const { initProcessListeners } = useRunningProcesses();
const { initRpcListeners } = useDiscordRpc();
const { initDiscordClientWatcher } = useDiscordClient();

onMounted(() => {
  initTheme();
  void initProcessListeners();
  void initRpcListeners();
  initDiscordClientWatcher();
});
</script>

<template>
  <MainLayout>
    <HomeView v-show="page === Pages.HOME" />
    <Playground v-show="page === Pages.PLAYGROUND" />
  </MainLayout>
  <ToastHost />
</template>
