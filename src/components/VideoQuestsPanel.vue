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

function questTone(quest: QuestInfo): 'green' | 'amber' | 'gray' {
  if (quest.claimed) return 'green';
  if (quest.completed || isWatching(quest)) return 'green';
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
  <section class="border-t border-zinc-200 py-6 dark:border-zinc-800">
    <div class="flex flex-wrap items-center justify-between gap-2">
      <div class="flex flex-wrap items-center gap-x-3 gap-y-1">
        <h2 class="eyebrow">Video quests</h2>
        <span v-if="overview" class="text-[11px] text-zinc-500 dark:text-zinc-400">
          {{ accountLabel }} ·
          {{ overview.account.source === 'official' ? 'official session' : 'manual token' }}
        </span>
      </div>
      <div class="flex items-center gap-1">
        <button
          type="button"
          class="btn btn-ghost"
          :disabled="isLoadingQuests"
          @click="loadQuests()"
        >
          {{ isLoadingQuests ? 'Loading…' : overview ? 'Refresh' : 'Load quests' }}
        </button>
        <button v-if="overview" type="button" class="btn btn-ghost" @click="handleForget">
          Forget
        </button>
      </div>
    </div>

    <p class="mt-1 text-[11px] leading-relaxed text-zinc-400 dark:text-zinc-500">
      Watch-video quests from the signed-in official Discord desktop session (kept in RAM only). Automation carries
      account risk.
    </p>

    <div v-if="questError" class="mt-3 space-y-1">
      <p class="alert-warn break-words">{{ questError }}</p>
      <p class="text-[11px] text-zinc-400 dark:text-zinc-500">
        Keep the official Discord app open and logged in, then try again — or use a token manually below.
      </p>
    </div>

    <template v-if="overview">
      <p v-if="enrollmentBlocked" class="alert-warn mt-2">
        Quest enrollment is blocked by Discord until {{ enrollmentBlocked }}.
      </p>
      <p v-if="accessSuspended" class="alert-warn mt-2">
        Quest access is suspended by Discord until {{ accessSuspended }}.
      </p>

      <p
        v-if="overview.video_quests.length === 0"
        class="mt-3 text-xs text-zinc-400 dark:text-zinc-500"
      >
        No active watch-video quests.<template v-if="isLoadingQuests"> Refreshing…</template>
      </p>

      <ul
        v-else
        class="mt-3 divide-y divide-zinc-100 border-y border-zinc-100 dark:divide-zinc-800/80 dark:border-zinc-800/80"
      >
        <li v-for="quest in overview.video_quests" :key="quest.id" class="py-3.5">
          <div class="flex flex-wrap items-start justify-between gap-2">
            <div class="min-w-0">
              <div class="flex flex-wrap items-center gap-x-2 gap-y-1">
                <span class="text-sm font-medium text-zinc-900 dark:text-zinc-100">{{ quest.name }}</span>
                <StatusBadge :tone="questTone(quest)" dot :pulse="isWatching(quest)">
                  {{ questStatusText(quest) }}
                </StatusBadge>
              </div>
              <p class="mt-1 text-[11px] text-zinc-400 dark:text-zinc-500">
                <span class="text-zinc-500 dark:text-zinc-400">{{ quest.game_name }}</span>
                <template v-if="quest.publisher"> · {{ quest.publisher }}</template>
                · {{ describeExpiry(quest.expires_at) }}
              </p>
              <p v-if="quest.rewards.length > 0" class="mt-0.5 text-[11px] text-zinc-400 dark:text-zinc-500">
                Reward: <span class="text-zinc-500 dark:text-zinc-400">{{ quest.rewards.join(', ') }}</span>
              </p>
            </div>

            <div class="flex shrink-0 items-center gap-1">
              <button
                v-if="!quest.enrolled"
                type="button"
                class="btn btn-primary"
                :disabled="busyQuestId === quest.id"
                @click="enrollQuest(quest)"
              >
                {{ busyQuestId === quest.id ? 'Accepting…' : 'Accept' }}
              </button>
              <template v-else>
                <button
                  v-if="!quest.completed"
                  type="button"
                  class="btn"
                  :class="isWatching(quest) ? 'btn-outline' : 'btn-primary'"
                  :disabled="!quest.video_task_key"
                  :title="quest.video_task_key ? undefined : 'This quest has no video task to report'"
                  @click="isWatching(quest) ? stopWatcher(quest.id) : startWatching(quest)"
                >
                  {{ isWatching(quest) ? 'Stop' : 'Watch' }}
                </button>
                <button
                  v-if="quest.completed && !quest.claimed"
                  type="button"
                  class="btn btn-primary"
                  :disabled="busyQuestId === quest.id"
                  @click="claimQuestReward(quest)"
                >
                  {{ busyQuestId === quest.id ? 'Claiming…' : 'Claim reward' }}
                </button>
              </template>
            </div>
          </div>

          <div class="mt-2.5 flex items-center gap-3">
            <div class="h-1 flex-1 overflow-hidden rounded-full bg-zinc-200 dark:bg-zinc-800">
              <div
                class="h-full rounded-full bg-zinc-900 transition-all duration-500 dark:bg-zinc-100"
                :style="{ width: `${videoQuestPercent(quest)}%` }"
              ></div>
            </div>
            <span class="shrink-0 font-mono text-[11px] tabular-nums text-zinc-400 dark:text-zinc-500">
              {{ formatClock(quest.video_progress_seconds) }} /
              {{ formatDurationLabel(quest.video_target_seconds) }} · {{ videoQuestPercent(quest) }}%
            </span>
          </div>
          <p v-if="isWatching(quest)" class="mt-1.5 text-[11px] text-zinc-400 dark:text-zinc-500">
            Reporting progress every few seconds — keep the official Discord app open.
          </p>
          <p v-else-if="!quest.enrolled" class="mt-1.5 text-[11px] text-zinc-400 dark:text-zinc-500">
            Accept the quest first so Discord tracks progress.
          </p>
        </li>
      </ul>

      <p
        v-if="overview.other_quests.length > 0"
        class="mt-3 text-[11px] text-zinc-400 dark:text-zinc-500"
      >
        {{ overview.other_quests.length }} other active
        {{ overview.other_quests.length === 1 ? 'quest uses' : 'quests use' }} the game launcher above.
      </p>
    </template>

    <div class="mt-4">
      <button type="button" class="link" @click="showTokenForm = !showTokenForm">
        {{ showTokenForm ? 'Hide manual token' : 'Use a token manually' }}
      </button>

      <div v-if="showTokenForm" class="mt-2 space-y-2">
        <div class="flex flex-wrap items-center gap-2">
          <input
            v-model="tokenInput"
            type="password"
            autocomplete="off"
            spellcheck="false"
            placeholder="Paste Discord user token…"
            class="input min-w-48 flex-1 font-mono"
            @keydown.enter.prevent="handleSaveToken"
          />
          <button
            type="button"
            class="btn btn-primary"
            :disabled="isSavingToken || !tokenInput.trim()"
            @click="handleSaveToken"
          >
            {{ isSavingToken ? 'Checking…' : 'Use token' }}
          </button>
        </div>
        <p class="text-[11px] leading-relaxed text-amber-700 dark:text-amber-400/90">
          Pasting a user token violates Discord's Terms of Service and can get your account limited. It is kept in
          memory only until the app closes.
        </p>
      </div>
    </div>
  </section>
</template>
