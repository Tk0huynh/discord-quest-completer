<script setup lang="ts">
import { computed, ref } from 'vue';
import { useGlobalState } from '@/composables/app-state';
import { useDiscordRpc } from '@/composables/use-discord-rpc';
import { useRunningProcesses } from '@/composables/use-running-processes';
import StatusBadge from '@/components/StatusBadge.vue';

const { logs, clearLogs } = useGlobalState();
const { isConnected, isConnecting, connectRpc, disconnectRpc } = useDiscordRpc();
const { runningList } = useRunningProcesses();

const rpcAppId = ref('');
const rpcDetails = ref('');
const rpcState = ref('');
const rpcKind = ref(0);

const rpcKinds = [
  { value: 0, label: 'Playing' },
  { value: 3, label: 'Watching' },
  { value: 2, label: 'Listening' },
  { value: 5, label: 'Competing' },
];

const isValidAppId = computed(() => /^\d{5,20}$/.test(rpcAppId.value.trim()));

const logTypeClasses: Record<string, string> = {
  info: 'text-blue-400',
  error: 'text-red-400',
  warning: 'text-yellow-400',
  debug: 'text-green-400',
};

async function toggleRpc() {
  if (isConnected.value || isConnecting.value) {
    await disconnectRpc();
    return;
  }
  if (!isValidAppId.value) return;
  const activity: Record<string, unknown> = {
    app_id: rpcAppId.value.trim(),
    activity_kind: rpcKind.value,
  };
  if (rpcDetails.value.trim()) activity.details = rpcDetails.value.trim();
  if (rpcState.value.trim()) activity.state = rpcState.value.trim();
  await connectRpc(activity);
}
</script>

<template>
  <div class="container mx-auto max-w-4xl space-y-5 p-4">
    <div>
      <h1 class="text-2xl font-bold text-gray-900 dark:text-white">Playground</h1>
      <p class="mt-1 text-sm text-gray-500 dark:text-gray-400">
        Diagnostics: preview Discord Rich Presence with your own App ID and inspect app logs. Dummy launches and
        quest completion happen on the Home tab.
      </p>
    </div>

    <div class="space-y-3 rounded-lg bg-white p-4 shadow dark:bg-gray-800">
      <div class="flex items-center justify-between gap-2">
        <h2 class="text-sm font-semibold text-gray-800 dark:text-gray-100">Rich Presence test (does not count for quests)</h2>
        <StatusBadge v-if="isConnected" tone="green" dot pulse>Connected</StatusBadge>
        <StatusBadge v-else-if="isConnecting" tone="amber" dot pulse>Connecting…</StatusBadge>
        <StatusBadge v-else tone="gray">Disconnected</StatusBadge>
      </div>
      <p class="text-xs leading-relaxed text-gray-500 dark:text-gray-400">
        Sends a Rich Presence activity through Discord's local RPC. This is only a preview tool: it
        <strong>never advances quests</strong> and requires a Discord client with RPC enabled. Use an App ID you own or
        have permission to use.
      </p>
      <div class="grid grid-cols-1 gap-2 sm:grid-cols-2">
        <label class="flex flex-col gap-1 text-xs text-gray-500 dark:text-gray-400">
          Application ID
          <input
            v-model="rpcAppId"
            type="text"
            inputmode="numeric"
            placeholder="e.g. 1234567890123456789"
            class="rounded-lg border border-gray-300 bg-white px-3 py-2 font-mono text-sm text-gray-800 focus:border-indigo-500 focus:outline-none focus:ring-2 focus:ring-indigo-500/30 dark:border-gray-600 dark:bg-gray-900 dark:text-gray-100"
          />
        </label>
        <label class="flex flex-col gap-1 text-xs text-gray-500 dark:text-gray-400">
          Activity type
          <select
            v-model.number="rpcKind"
            class="rounded-lg border border-gray-300 bg-white px-3 py-2 text-sm text-gray-800 focus:border-indigo-500 focus:outline-none focus:ring-2 focus:ring-indigo-500/30 dark:border-gray-600 dark:bg-gray-900 dark:text-gray-100"
          >
            <option v-for="kind in rpcKinds" :key="kind.value" :value="kind.value">{{ kind.label }}</option>
          </select>
        </label>
        <label class="flex flex-col gap-1 text-xs text-gray-500 dark:text-gray-400">
          Details (optional)
          <input
            v-model="rpcDetails"
            type="text"
            maxlength="128"
            placeholder="Shown on the first line"
            class="rounded-lg border border-gray-300 bg-white px-3 py-2 text-sm text-gray-800 focus:border-indigo-500 focus:outline-none focus:ring-2 focus:ring-indigo-500/30 dark:border-gray-600 dark:bg-gray-900 dark:text-gray-100"
          />
        </label>
        <label class="flex flex-col gap-1 text-xs text-gray-500 dark:text-gray-400">
          State (optional)
          <input
            v-model="rpcState"
            type="text"
            maxlength="128"
            placeholder="Shown on the second line"
            class="rounded-lg border border-gray-300 bg-white px-3 py-2 text-sm text-gray-800 focus:border-indigo-500 focus:outline-none focus:ring-2 focus:ring-indigo-500/30 dark:border-gray-600 dark:bg-gray-900 dark:text-gray-100"
          />
        </label>
      </div>
      <div class="flex flex-wrap items-center gap-3">
        <button
          type="button"
          class="rounded-lg bg-blue-500 px-4 py-2 text-sm font-medium text-white transition-colors hover:bg-blue-600 disabled:cursor-not-allowed disabled:opacity-60"
          :disabled="isConnecting || (!isConnected && !isValidAppId)"
          @click="toggleRpc"
        >
          {{ isConnected ? 'Disconnect RPC' : isConnecting ? 'Connecting…' : 'Connect Rich Presence' }}
        </button>
        <span v-if="!isConnected && !isValidAppId" class="text-xs text-gray-500 dark:text-gray-400">
          Enter a numeric Application ID to connect.
        </span>
      </div>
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
