<script setup lang="ts">
import { computed, ref } from 'vue';
import { useGlobalState } from '@/composables/app-state';
import { useDiscordRpc } from '@/composables/use-discord';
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
  info: 'text-zinc-500 dark:text-zinc-400',
  error: 'text-red-500 dark:text-red-400',
  warning: 'text-amber-600 dark:text-amber-400',
  debug: 'text-zinc-400 dark:text-zinc-500',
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
  <div class="mx-auto w-full max-w-3xl px-5 pb-24 pt-8">
    <div class="flex items-baseline justify-between gap-3">
      <h1 class="text-base font-medium tracking-tight">Playground</h1>
      <span class="eyebrow">Diagnostics</span>
    </div>

    <!-- Rich Presence -->
    <section class="mt-5 border-t border-zinc-200 pt-5 dark:border-zinc-800">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <h2 class="eyebrow">Rich Presence test</h2>
        <StatusBadge v-if="isConnected" tone="green" dot pulse>Connected</StatusBadge>
        <StatusBadge v-else-if="isConnecting" tone="amber" dot pulse>Connecting…</StatusBadge>
        <StatusBadge v-else tone="gray" dot>Disconnected</StatusBadge>
      </div>
      <p class="mt-1 text-[11px] leading-relaxed text-zinc-400 dark:text-zinc-500">
        Preview only — never advances quests. Requires a Discord client with RPC enabled.
      </p>

      <div class="mt-3 grid grid-cols-1 gap-3 sm:grid-cols-2">
        <div>
          <label for="rpc-app-id" class="label">Application ID</label>
          <input
            id="rpc-app-id"
            v-model="rpcAppId"
            type="text"
            inputmode="numeric"
            placeholder="e.g. 1234567890123456789"
            class="input font-mono"
          />
        </div>
        <div>
          <label for="rpc-kind" class="label">Activity type</label>
          <select id="rpc-kind" v-model.number="rpcKind" class="input">
            <option v-for="kind in rpcKinds" :key="kind.value" :value="kind.value">{{ kind.label }}</option>
          </select>
        </div>
        <div>
          <label for="rpc-details" class="label">Details (optional)</label>
          <input id="rpc-details" v-model="rpcDetails" type="text" maxlength="128" placeholder="First line" class="input" />
        </div>
        <div>
          <label for="rpc-state" class="label">State (optional)</label>
          <input id="rpc-state" v-model="rpcState" type="text" maxlength="128" placeholder="Second line" class="input" />
        </div>
      </div>

      <div class="mt-3 flex flex-wrap items-center gap-2">
        <button
          type="button"
          class="btn"
          :class="isConnected ? 'btn-outline' : 'btn-primary'"
          :disabled="isConnecting || (!isConnected && !isValidAppId)"
          @click="toggleRpc"
        >
          {{ isConnected ? 'Disconnect' : isConnecting ? 'Connecting…' : 'Connect' }}
        </button>
        <span v-if="!isConnected && !isValidAppId" class="text-[11px] text-zinc-400 dark:text-zinc-500">
          Enter a numeric Application ID.
        </span>
      </div>
    </section>

    <!-- Running dummies -->
    <section class="mt-6 border-t border-zinc-200 pt-5 dark:border-zinc-800">
      <h2 class="eyebrow">Running dummies</h2>
      <p v-if="runningList.length === 0" class="mt-2 text-xs text-zinc-400 dark:text-zinc-500">
        None
      </p>
      <ul v-else class="mt-2 space-y-1.5">
        <li v-for="process in runningList" :key="process.key" class="flex items-center gap-2 text-xs">
          <span class="inline-block h-1.5 w-1.5 shrink-0 animate-pulse rounded-full bg-emerald-500"></span>
          <span class="font-medium">{{ process.gameName }}</span>
          <span class="truncate font-mono text-[11px] text-zinc-400 dark:text-zinc-500">
            {{ process.executableName }} · {{ process.origin }}{{ process.pid ? ` · PID ${process.pid}` : '' }}
          </span>
        </li>
      </ul>
    </section>

    <!-- Logs -->
    <section class="mt-6 border-t border-zinc-200 pt-5 dark:border-zinc-800">
      <div class="flex items-center justify-between gap-2">
        <h2 class="eyebrow">Logs</h2>
        <button type="button" class="btn btn-ghost" @click="clearLogs">Clear</button>
      </div>

      <div
        class="mt-2 max-h-80 overflow-y-auto rounded-md border border-zinc-200 p-3 font-mono text-[11px] leading-relaxed dark:border-zinc-800"
      >
        <p v-if="logs.length === 0" class="text-zinc-400 dark:text-zinc-500">No logs.</p>
        <ul v-else class="space-y-0.5">
          <li v-for="(log, index) in logs" :key="index" class="break-words">
            <span class="text-zinc-400 dark:text-zinc-600">{{ new Date(log.timestamp).toLocaleTimeString() }}</span>
            <span class="ml-1.5" :class="logTypeClasses[log.type] ?? 'text-zinc-400'">{{ log.type }}</span>
            <span class="ml-2 text-zinc-600 dark:text-zinc-300">{{ log.message }}</span>
          </li>
        </ul>
      </div>
    </section>
  </div>
</template>
