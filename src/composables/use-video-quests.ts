import { ref } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import type { QuestAccount, QuestInfo, QuestOverview, VideoProgressResult } from '@/types';
import { errorMessage, isTauriRuntime } from '@/lib/platform';
import { nextVideoTimestamp } from '@/lib/discord-quests';
import { addLog, pushToast } from './app-state';

/** How often automatic watching reports progress to Discord. */
const WATCH_TICK_MS = 3000;

interface WatchSession {
  timer: number;
  startedAt: number;
  sending: boolean;
}

const overview = ref<QuestOverview | null>(null);
const isLoadingQuests = ref(false);
const questError = ref<string | null>(null);
const busyQuestId = ref<string | null>(null);
const isSavingToken = ref(false);
const watching = ref<Record<string, boolean>>({});
const sessions = new Map<string, WatchSession>();

function replaceQuest(questId: string, patch: Partial<QuestInfo>) {
  const current = overview.value;
  if (!current) return;
  const apply = (list: QuestInfo[]) =>
    list.map((quest) => (quest.id === questId ? { ...quest, ...patch } : quest));
  overview.value = {
    ...current,
    video_quests: apply(current.video_quests),
    other_quests: apply(current.other_quests),
  };
}

function stopWatcher(questId: string) {
  const session = sessions.get(questId);
  if (!session) return;
  clearInterval(session.timer);
  sessions.delete(questId);
  const next = { ...watching.value };
  delete next[questId];
  watching.value = next;
}

function stopAllWatchers() {
  for (const questId of [...sessions.keys()]) stopWatcher(questId);
}

/** Loads active quests for the signed-in official Discord account. */
async function loadQuests(options: { silent?: boolean } = {}): Promise<void> {
  if (!isTauriRuntime()) {
    questError.value = 'Discord video quests require the desktop app.';
    return;
  }
  if (isLoadingQuests.value) return;
  isLoadingQuests.value = true;
  try {
    const next = await invoke<QuestOverview>('discord_video_quests');
    overview.value = next;
    questError.value = null;
  } catch (error) {
    const message = errorMessage(error);
    questError.value = message;
    if (!options.silent) addLog('error', `Could not load Discord video quests: ${message}`);
  } finally {
    isLoadingQuests.value = false;
  }
}

/** Accepts a quest so Discord starts tracking its video task. */
async function enrollQuest(quest: QuestInfo): Promise<void> {
  if (busyQuestId.value || !isTauriRuntime()) return;
  busyQuestId.value = quest.id;
  try {
    await invoke('discord_enroll_quest', { quest_id: quest.id });
    addLog('info', `Accepted Discord quest: ${quest.name}.`);
    pushToast('success', `Accepted quest: ${quest.name}.`);
    await loadQuests({ silent: true });
  } catch (error) {
    const message = errorMessage(error);
    addLog('error', `Could not accept ${quest.name}: ${message}`);
    pushToast('error', `Could not accept quest: ${message}`, 6500);
  } finally {
    busyQuestId.value = null;
  }
}

/** Starts reporting watch progress automatically until the target is reached. */
function startWatching(quest: QuestInfo): void {
  if (!isTauriRuntime()) {
    pushToast('error', 'Discord video quests require the desktop app.');
    return;
  }
  const taskKey = quest.video_task_key;
  if (!taskKey) {
    pushToast('warning', 'This quest has no watch-video task.');
    return;
  }
  if (sessions.has(quest.id)) return;

  const session: WatchSession = {
    timer: 0,
    startedAt: Date.now(),
    sending: false,
  };

  const tick = async () => {
    if (session.sending) return;
    const elapsedSeconds = (Date.now() - session.startedAt) / 1000;
    const timestamp = nextVideoTimestamp(quest, elapsedSeconds);
    session.sending = true;
    try {
      const result = await invoke<VideoProgressResult>('discord_video_progress', {
        quest_id: quest.id,
        task_key: taskKey,
        timestamp,
      });
      replaceQuest(quest.id, {
        video_progress_seconds: Math.max(timestamp, result.progress_seconds),
        completed: result.completed,
        claimed: result.claimed,
      });
      if (result.completed) {
        stopWatcher(quest.id);
        addLog('info', `Video quest completed: ${quest.name}.`);
        pushToast('success', `Video quest completed: ${quest.name}. You can claim the reward now.`, 6500);
        void loadQuests({ silent: true });
      }
    } catch (error) {
      stopWatcher(quest.id);
      const message = errorMessage(error);
      addLog('error', `Video progress failed for ${quest.name}: ${message}`);
      pushToast('error', `Video progress failed: ${message}`, 6500);
    } finally {
      session.sending = false;
    }
  };

  session.timer = window.setInterval(() => {
    void tick();
  }, WATCH_TICK_MS);
  sessions.set(quest.id, session);
  watching.value = { ...watching.value, [quest.id]: true };
  void tick();
  addLog('info', `Started automatic video progress for ${quest.name}.`);
}

/** Claims the reward of a completed quest. */
async function claimQuestReward(quest: QuestInfo): Promise<void> {
  if (busyQuestId.value || !isTauriRuntime()) return;
  busyQuestId.value = quest.id;
  try {
    await invoke('discord_claim_quest_reward', { quest_id: quest.id });
    replaceQuest(quest.id, { claimed: true });
    addLog('info', `Claimed reward for ${quest.name}.`);
    pushToast('success', `Claimed reward for ${quest.name}.`);
    await loadQuests({ silent: true });
  } catch (error) {
    const message = errorMessage(error);
    addLog('error', `Could not claim reward for ${quest.name}: ${message}`);
    pushToast('error', `Could not claim reward: ${message}`, 6500);
  } finally {
    busyQuestId.value = null;
  }
}

/** Validates and uses a manually pasted Discord user token (RAM only). */
async function saveManualToken(token: string): Promise<boolean> {
  const trimmed = token.trim();
  if (!trimmed || isSavingToken.value) return false;
  isSavingToken.value = true;
  try {
    const account = await invoke<QuestAccount>('discord_set_token', { token: trimmed });
    const label = account.global_name || account.username;
    addLog('info', `Using a manually entered Discord token for ${account.username} (RAM only).`);
    pushToast('success', `Connected to Discord as ${label}.`);
    await loadQuests({ silent: true });
    return true;
  } catch (error) {
    const message = errorMessage(error);
    addLog('error', `Discord token was rejected: ${message}`);
    pushToast('error', `Discord token was rejected: ${message}`, 6500);
    return false;
  } finally {
    isSavingToken.value = false;
  }
}

/** Drops the in-memory Discord session (token is never stored on disk). */
async function forgetSession(): Promise<void> {
  stopAllWatchers();
  try {
    await invoke('discord_forget_session');
  } catch (error) {
    addLog('warning', `Could not clear the Discord session: ${errorMessage(error)}`);
  }
  overview.value = null;
  questError.value = null;
  addLog('info', 'Cleared the in-memory Discord session.');
}

export function useVideoQuests() {
  return {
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
    stopAllWatchers,
    claimQuestReward,
    saveManualToken,
    forgetSession,
  };
}
