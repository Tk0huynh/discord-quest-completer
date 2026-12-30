<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import type { QuestInfo } from '@/types';
import {
  describeExpiry,
  formatClock,
  formatDurationLabel,
  videoQuestPercent,
} from '@/lib/discord-quests';
import { useVideoQuests } from '@/composables/use-video-quests';
import StatusBadge from './StatusBadge.vue';

const {
  overview,
  isLoadingQuests,
  questError,
  busyQuestId,
  isSavingToken,
  watching,
  loadQuests,
  enrollQuest,
  startWatching,
  stopWatcher,
  claimQuestReward,
  saveManualToken,
  forgetSession,
} = useVideoQuests();

const showTokenForm = ref(false);
const tokenInput = ref('');

const accountLabel = computed(() => {
  const account = overview.value?.account;
  if (!account) return '';
  return account.global_name
    ? `${account.global_name} (@${account.username})`
    : `@${account.username}`;
});

const enrollmentBlocked = computed(() => formatDate(overview.value?.enrollment_blocked_until ?? null));
const accessSuspended = computed(() => formatDate(overview.value?.access_suspended_until ?? null));

function formatDate(value: string | null): string {
  if (!value) return '';
  const time = Date.parse(value);
  return Number.isFinite(time) ? new Date(time).toLocaleString() : value;
}

function isWatching(quest: QuestInfo): boolean {
  return Boolean(watching.value[quest.id]);
}

function questTone(quest: QuestInfo): 'green' | 'indigo' | 'amber' | 'gray' {
  if (quest.claimed) return 'green';
  if (quest.completed) return 'indigo';
  if (!quest.enrolled) return 'amber';
  return 'gray';
}

function questStatusText(quest: QuestInfo): string {
  if (quest.claimed) return 'Reward claimed';
  if (quest.completed) return 'Completed — claim reward';
  if (!quest.enrolled) return 'Not accepted';
  if (isWatching(quest)) return 'Watching…';
  return 'Accepted';
}

async function handleSaveToken() {
  if (!tokenInput.value.trim() || isSavingToken.value) return;
  const saved = await saveManualToken(tokenInput.value);
  if (saved) {
    tokenInput.value = '';
    showTokenForm.value = false;
  }
}

async function handleForget() {
  await forgetSession();
}

onMounted(() => {
  void loadQuests();
});
</script>

<template>
  <section class="mt-6 rounded-lg bg-white p-4 shadow dark:bg-gray-800">
    <div class="flex flex-wrap items-center justify-between gap-2">
      <div class="flex flex-wrap items-center gap-2">
        <h2 class="text-lg font-bold text-gray-900 dark:text-white">Video quests</h2>
        <StatusBadge v-if="overview" tone="indigo"> {{ accountLabel }} </StatusBadge>
        <StatusBadge v-if="overview" :tone="overview.account.source === 'official' ? 'green' : 'amber'">
          {{ overview.account.source === 'official' ? 'Official Discord session' : 'Manual token' }}
        </StatusBadge>
      </div>
      <div class="flex flex-wrap items-center gap-2">
        <button
          type="button"
          class="rounded-md bg-gray-200 px-3 py-1.5 text-xs font-medium text-gray-700 transition-colors hover:bg-gray-300 disabled:cursor-not-allowed disabled:opacity-60 dark:bg-gray-600 dark:text-white dark:hover:bg-gray-500"
          :disabled="isLoadingQuests"
          @click="loadQuests()"
        >
          {{ isLoadingQuests ? 'Loading…' : overview ? 'Refresh quests' : 'Load quests' }}
        </button>
      </div>
    </div>

    <p class="mt-2 text-xs leading-relaxed text-gray-500 dark:text-gray-400">
      Discord “Watch video” quests. The app reads the session of the signed-in
      <strong>official Discord desktop app</strong> on this PC (kept in RAM only, never written to disk), reports watch
      progress, and lets you claim rewards once a quest completes. Automation can trigger Discord limits — use at your
      own risk.
    </p>

    <div
      v-if="questError"
      class="mt-3 rounded-lg border border-amber-300 bg-amber-50/70 px-3 py-2 text-xs leading-relaxed text-amber-800 dark:border-amber-500/40 dark:bg-amber-500/10 dark:text-amber-200"
    >
      <p class="font-medium">Could not load Discord quests</p>
      <p class="mt-0.5 break-words">{{ questError }}</p>
      <p class="mt-1 text-amber-700/90 dark:text-amber-300/90">
        Make sure the official Discord desktop app is open and logged in, then press Load quests again. On Windows the
        session is read automatically; on other systems paste a user token below.
      </p>
    </div>

    <template v-if="overview">
      <div v-if="enrollmentBlocked || accessSuspended" class="mt-3 space-y-1">
        <p
          v-if="enrollmentBlocked"
          class="rounded-lg border border-amber-300 bg-amber-50/70 px-3 py-2 text-xs text-amber-800 dark:border-amber-500/40 dark:bg-amber-500/10 dark:text-amber-200"
        >
          Quest enrollment is blocked by Discord until <span class="font-medium">{{ enrollmentBlocked }}</span>.
        </p>
        <p
          v-if="accessSuspended"
          class="rounded-lg border border-amber-300 bg-amber-50/70 px-3 py-2 text-xs text-amber-800 dark:border-amber-500/40 dark:bg-amber-500/10 dark:text-amber-200"
        >
          Quest access is suspended by Discord until <span class="font-medium">{{ accessSuspended }}</span>.
        </p>
      </div>

      <p
        v-if="overview.video_quests.length === 0"
        class="mt-3 rounded-lg border border-dashed border-gray-300 px-3 py-5 text-center text-sm text-gray-500 dark:border-gray-600 dark:text-gray-400"
      >
        No active watch-video quests for this account.
        <template v-if="isLoadingQuests"> Refreshing…</template>
      </p>

      <ul v-else class="mt-3 space-y-3">
        <li
          v-for="quest in overview.video_quests"
          :key="quest.id"
          class="rounded-lg border border-gray-200 p-3 dark:border-gray-700"
        >
          <div class="flex flex-wrap items-start justify-between gap-2">
            <div class="min-w-0">
              <div class="flex flex-wrap items-center gap-2">
                <span class="font-semibold text-gray-800 dark:text-white">{{ quest.name }}</span>
                <StatusBadge :tone="questTone(quest)" :dot="isWatching(quest)" :pulse="isWatching(quest)">
                  {{ questStatusText(quest) }}
                </StatusBadge>
              </div>
              <div class="mt-1 text-xs text-gray-500 dark:text-gray-400">
                <span class="font-medium text-gray-600 dark:text-gray-300">{{ quest.game_name }}</span>
                <template v-if="quest.publisher"> · {{ quest.publisher }}</template>
                · {{ describeExpiry(quest.expires_at) }}
              </div>
              <div v-if="quest.rewards.length > 0" class="mt-0.5 text-xs text-gray-500 dark:text-gray-400">
                Reward: <span class="text-gray-600 dark:text-gray-300">{{ quest.rewards.join(', ') }}</span>
              </div>
            </div>

            <div class="flex shrink-0 flex-wrap items-center gap-2">
              <button
                v-if="!quest.enrolled"
                type="button"
                class="rounded-md bg-indigo-600 px-3 py-1.5 text-xs font-medium text-white transition-colors hover:bg-indigo-700 disabled:cursor-not-allowed disabled:opacity-60"
                :disabled="busyQuestId === quest.id"
                @click="enrollQuest(quest)"
              >
                {{ busyQuestId === quest.id ? 'Accepting…' : 'Accept quest' }}
              </button>
              <template v-else>
                <button
                  v-if="!quest.completed"
                  type="button"
                  class="rounded-md px-3 py-1.5 text-xs font-medium text-white transition-colors disabled:cursor-not-allowed disabled:opacity-60"
                  :class="
                    isWatching(quest)
                      ? 'bg-red-500 hover:bg-red-600'
                      : 'bg-blue-500 hover:bg-blue-600'
                  "
                  :disabled="!quest.video_task_key"
                  :title="quest.video_task_key ? '' : 'This quest has no video task to report'"
                  @click="isWatching(quest) ? stopWatcher(quest.id) : startWatching(quest)"
                >
                  {{ isWatching(quest) ? 'Stop watching' : 'Watch automatically' }}
                </button>
                <button
                  v-if="quest.completed && !quest.claimed"
                  type="button"
                  class="rounded-md bg-emerald-600 px-3 py-1.5 text-xs font-medium text-white transition-colors hover:bg-emerald-700 disabled:cursor-not-allowed disabled:opacity-60"
                  :disabled="busyQuestId === quest.id"
                  @click="claimQuestReward(quest)"
                >
                  {{ busyQuestId === quest.id ? 'Claiming…' : 'Claim reward' }}
                </button>
              </template>
            </div>
          </div>

          <div class="mt-3">
            <div class="h-2 w-full overflow-hidden rounded-full bg-gray-200 dark:bg-gray-700">
              <div
                class="h-full rounded-full bg-indigo-500 transition-all duration-500"
                :style="{ width: `${videoQuestPercent(quest)}%` }"
              ></div>
            </div>
            <div class="mt-1.5 flex flex-wrap items-center justify-between gap-x-3 gap-y-0.5 text-[11px] text-gray-500 dark:text-gray-400">
              <span>
                Watched {{ formatClock(quest.video_progress_seconds) }} /
                {{ formatDurationLabel(quest.video_target_seconds) }}
                ({{ videoQuestPercent(quest) }}%)
              </span>
              <span v-if="isWatching(quest)" class="text-blue-600 dark:text-blue-400">
                Reporting progress every few seconds — keep the official Discord app open.
              </span>
              <span v-else-if="!quest.enrolled" class="text-amber-600 dark:text-amber-400">
                Accept the quest first so Discord tracks progress.
              </span>
            </div>
          </div>
        </li>
      </ul>

      <p
        v-if="overview.other_quests.length > 0"
        class="mt-3 text-xs text-gray-500 dark:text-gray-400"
      >
        {{ overview.other_quests.length }} other active
        {{ overview.other_quests.length === 1 ? 'quest is' : 'quests are' }} not watch-video quests. Use the game
        launcher above for play quests.
      </p>
    </template>

    <div class="mt-3 border-t border-gray-200 pt-3 dark:border-gray-700">
      <div class="flex flex-wrap items-center gap-2">
        <button
          type="button"
          class="rounded-md border border-gray-300 px-2.5 py-1 text-xs font-medium text-gray-600 transition-colors hover:bg-gray-100 dark:border-gray-600 dark:text-gray-300 dark:hover:bg-gray-700/60"
          @click="showTokenForm = !showTokenForm"
        >
          {{ showTokenForm ? 'Hide manual token' : 'Use a token manually' }}
        </button>
        <button
          v-if="overview"
          type="button"
          class="rounded-md px-2.5 py-1 text-xs font-medium text-red-500 transition-colors hover:bg-red-50 dark:hover:bg-red-500/10"
          @click="handleForget"
        >
          Forget session
        </button>
        <span class="text-[11px] text-gray-500 dark:text-gray-400">
          The token is kept in memory only and cleared when the app closes.
        </span>
      </div>

      <div v-if="showTokenForm" class="mt-2 flex flex-wrap items-center gap-2">
        <input
          v-model="tokenInput"
          type="password"
          autocomplete="off"
          spellcheck="false"
          placeholder="Paste Discord user token…"
          class="min-w-0 flex-1 rounded-lg border border-gray-300 bg-white px-3 py-1.5 font-mono text-xs text-gray-800 focus:border-indigo-500 focus:outline-none focus:ring-2 focus:ring-indigo-500/30 dark:border-gray-600 dark:bg-gray-900 dark:text-gray-100"
          @keydown.enter.prevent="handleSaveToken"
        />
        <button
          type="button"
          class="rounded-md bg-indigo-600 px-3 py-1.5 text-xs font-medium text-white transition-colors hover:bg-indigo-700 disabled:cursor-not-allowed disabled:opacity-60"
          :disabled="isSavingToken || !tokenInput.trim()"
          @click="handleSaveToken"
        >
          {{ isSavingToken ? 'Checking…' : 'Use token' }}
        </button>
      </div>
      <p v-if="showTokenForm" class="mt-1.5 text-[11px] leading-relaxed text-amber-700 dark:text-amber-300">
        Pasting a user token is a self-bot style action that goes against Discord's Terms of Service and can get your
        account limited. Only use it if automatic detection from the official Discord app does not work for you.
      </p>
    </div>
  </section>
</template>
