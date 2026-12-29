<script setup lang="ts">
import { useGlobalState } from '@/composables/app-state';
import { useDiscordRpc } from '@/composables/use-discord-rpc';
import { useRunningProcesses } from '@/composables/use-running-processes';
import StatusBadge from '@/components/StatusBadge.vue';

const { logs, clearLogs } = useGlobalState();
const { isConnected, isConnecting, connectRpc, disconnectRpc } = useDiscordRpc();
const { runningList } = useRunningProcesses();

const logTypeClasses: Record<string, string> = {
  info: 'text-blue-400',
  error: 'text-red-400',
  warning: 'text-yellow-400',
  debug: 'text-green-400',
};

function createAgoTimestamp(input: string): number {
  const parts = input.split(' ');
  let hours = 0;
  let minutes = 0;
  for (const part of parts) {
    if (part.includes('h')) hours = parseInt(part, 10);
    else if (part.includes('m')) minutes = parseInt(part, 10);
  }
  const date = new Date();
  date.setHours(date.getHours() - hours);
  date.setMinutes(date.getMinutes() - minutes);
  return Math.floor(date.getTime() / 1000);
}

async function discordTest() {
  if (isConnected.value || isConnecting.value) {
    await disconnectRpc();
    return;
  }
  await connectRpc({
    app_id: '1361728268088381706',
    details: 'Jhabol',
    state: '/jhabol',
    activity_kind: 3, // Watching
    timestamp: createAgoTimestamp('1h 30m'),
  });
}
</script>

<template>
  <div class="container mx-auto max-w-4xl space-y-5 p-4">
    <div>
      <h1 class="text-2xl font-bold text-gray-900 dark:text-white">Playground</h1>
      <p class="mt-1 text-sm text-gray-500 dark:text-gray-400">
        Diagnostics: test the experimental Discord RPC bridge and inspect app logs. Dummy launches happen on
        the Home tab.
      </p>
    </div>

    <div class="flex flex-wrap items-center gap-3 rounded-lg bg-white p-4 shadow dark:bg-gray-800">
      <button
        type="button"
        class="rounded-lg bg-blue-500 px-4 py-2 font-medium text-white transition-colors hover:bg-blue-600 disabled:cursor-not-allowed disabled:opacity-60"
        :disabled="isConnecting"
        @click="discordTest"
      >
        {{ isConnected ? 'Disconnect test RPC' : isConnecting ? 'Connecting…' : 'Test Discord RPC' }}
      </button>
      <StatusBadge v-if="isConnected" tone="green" dot pulse>Connected</StatusBadge>
      <StatusBadge v-else-if="isConnecting" tone="amber" dot pulse>Connecting…</StatusBadge>
      <StatusBadge v-else tone="gray">Disconnected</StatusBadge>
      <span class="text-xs text-gray-500 dark:text-gray-400">
        Sends a sample “Watching” activity using test App ID 1361728268088381706.
      </span>
    </div>

    <div class="rounded-lg bg-white p-4 shadow dark:bg-gray-800">
      <h2 class="mb-2 text-sm font-semibold text-gray-800 dark:text-gray-100">Running dummies</h2>
      <p v-if="runningList.length === 0" class="text-sm text-gray-500 dark:text-gray-400">
        No dummy processes are running.
      </p>
      <ul v-else class="space-y-1 text-sm text-gray-600 dark:text-gray-300">
        <li v-for="process in runningList" :key="process.key" class="flex items-center gap-2">
          <span class="inline-block h-2 w-2 animate-pulse rounded-full bg-emerald-500"></span>
          <span class="font-medium">{{ process.gameName }}</span>
          <span class="font-mono text-xs text-gray-500 dark:text-gray-400">
            {{ process.executableName }} ({{ process.origin }}{{ process.pid ? `, PID ${process.pid}` : '' }})
          </span>
        </li>
      </ul>
    </div>

    <div class="rounded-lg border border-gray-200 bg-white p-4 shadow dark:border-gray-700 dark:bg-gray-800">
      <div class="mb-2 flex items-center justify-between">
        <h2 class="text-lg font-semibold text-gray-800 dark:text-gray-100">Logs</h2>
        <button
          type="button"
          class="rounded bg-gray-300 px-3 py-1 text-sm font-medium text-gray-800 transition-colors hover:bg-gray-400 dark:bg-gray-700 dark:text-gray-100 dark:hover:bg-gray-600"
          @click="clearLogs"
        >
          Clear logs
        </button>
      </div>

      <div class="max-h-80 overflow-y-auto rounded bg-gray-50 p-2 font-mono text-xs dark:bg-gray-900/60">
        <div v-if="logs.length === 0" class="p-1 text-gray-500 dark:text-gray-400">No logs available.</div>
        <ul v-else class="space-y-0.5">
          <li v-for="(log, index) in logs" :key="index" class="break-words">
            <span class="text-gray-400 dark:text-gray-500">[{{ new Date(log.timestamp).toLocaleTimeString() }}]</span>
            <span :class="logTypeClasses[log.type] ?? 'text-gray-400'">[{{ log.type.toUpperCase() }}]</span>
            <span class="ml-1 text-gray-700 dark:text-gray-200">{{ log.message }}</span>
          </li>
        </ul>
      </div>
    </div>
  </div>
</template>
