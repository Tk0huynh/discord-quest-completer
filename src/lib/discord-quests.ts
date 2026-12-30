import type { QuestInfo } from '@/types';

/** Clamps a seconds value to a non-negative integer; invalid input becomes 0. */
function safeSeconds(totalSeconds: number): number {
  if (!Number.isFinite(totalSeconds)) return 0;
  return Math.max(0, Math.floor(totalSeconds));
}

/** `MM:SS` below an hour, `H:MM:SS` from an hour onwards (used for progress text). */
export function formatClock(totalSeconds: number): string {
  const safe = safeSeconds(totalSeconds);
  const hours = Math.floor(safe / 3600);
  const minutes = Math.floor((safe % 3600) / 60);
  const seconds = safe % 60;
  const mm = String(minutes).padStart(2, '0');
  const ss = String(seconds).padStart(2, '0');
  return hours > 0 ? `${hours}:${mm}:${ss}` : `${mm}:${ss}`;
}

/** Compact human duration such as `45s`, `15m`, `1h 30m`. */
export function formatDurationLabel(totalSeconds: number): string {
  const safe = safeSeconds(totalSeconds);
  if (safe === 0) return '0s';
  const hours = Math.floor(safe / 3600);
  const minutes = Math.floor((safe % 3600) / 60);
  const seconds = safe % 60;
  const parts: string[] = [];
  if (hours > 0) parts.push(`${hours}h`);
  if (minutes > 0) parts.push(`${minutes}m`);
  if (seconds > 0 && hours === 0) parts.push(`${seconds}s`);
  return parts.join(' ');
}

/** Progress percentage (0-100) for a video quest, clamped and rounded. */
export function videoQuestPercent(quest: QuestInfo): number {
  if (quest.completed) return 100;
  const target = quest.video_target_seconds;
  if (!Number.isFinite(target) || target <= 0) return 0;
  const progress = Number.isFinite(quest.video_progress_seconds) ? quest.video_progress_seconds : 0;
  return Math.max(0, Math.min(100, Math.round((progress / target) * 100)));
}

/** Seconds to report to Discord for the current watch session, capped at target. */
export function nextVideoTimestamp(quest: QuestInfo, elapsedSeconds: number): number {
  const base = Number.isFinite(quest.video_progress_seconds) ? quest.video_progress_seconds : 0;
  const elapsed = Number.isFinite(elapsedSeconds) ? Math.max(0, elapsedSeconds) : 0;
  const total = base + elapsed;
  const target = quest.video_target_seconds;
  return Number.isFinite(target) && target > 0 ? Math.min(target, total) : total;
}

/** Human-friendly time left until a quest expires. */
export function describeExpiry(expiresAt: string | null | undefined, now: number = Date.now()): string {
  if (!expiresAt) return 'No expiry';
  const timestamp = Date.parse(expiresAt);
  if (!Number.isFinite(timestamp)) return 'No expiry';
  const remainingMs = timestamp - now;
  if (remainingMs <= 0) return 'Expired';
  const totalMinutes = Math.floor(remainingMs / 60_000);
  const days = Math.floor(totalMinutes / (60 * 24));
  const hours = Math.floor((totalMinutes % (60 * 24)) / 60);
  const minutes = totalMinutes % 60;
  if (days > 0) return `Ends in ${days}d ${hours}h`;
  if (hours > 0) return `Ends in ${hours}h ${minutes}m`;
  if (totalMinutes > 0) return `Ends in ${minutes}m`;
  return 'Ends in <1m';
}
