import { describe, expect, it } from 'vitest';
import type { QuestInfo } from '@/types';
import {
  describeExpiry,
  formatClock,
  formatDurationLabel,
  nextVideoTimestamp,
  videoQuestPercent,
} from './discord-quests';

function quest(overrides: Partial<QuestInfo> = {}): QuestInfo {
  return {
    id: '123',
    name: 'Watch a video',
    game_name: 'Test Game',
    publisher: null,
    expires_at: null,
    enrolled: true,
    completed: false,
    claimed: false,
    is_video: true,
    video_task_key: 'WATCH_VIDEO',
    video_task_type: 'WATCH_VIDEO',
    video_target_seconds: 900,
    video_progress_seconds: 0,
    has_desktop_task: false,
    has_console_task: false,
    tasks: [],
    rewards: [],
    ...overrides,
  };
}

describe('duration formatting', () => {
  it('formats clock values with and without hours', () => {
    expect(formatClock(0)).toBe('00:00');
    expect(formatClock(65)).toBe('01:05');
    expect(formatClock(900)).toBe('15:00');
    expect(formatClock(3725)).toBe('1:02:05');
    expect(formatClock(-10)).toBe('00:00');
    expect(formatClock(Number.NaN)).toBe('00:00');
  });

  it('formats compact durations', () => {
    expect(formatDurationLabel(0)).toBe('0s');
    expect(formatDurationLabel(45)).toBe('45s');
    expect(formatDurationLabel(900)).toBe('15m');
    expect(formatDurationLabel(3660)).toBe('1h 1m');
    expect(formatDurationLabel(5400)).toBe('1h 30m');
  });
});

describe('video quest progress', () => {
  it('computes clamped percentages and treats completed quests as full', () => {
    expect(videoQuestPercent(quest({ video_progress_seconds: 450 }))).toBe(50);
    expect(videoQuestPercent(quest({ video_progress_seconds: 5000 }))).toBe(100);
    expect(videoQuestPercent(quest({ completed: true, video_progress_seconds: 0 }))).toBe(100);
    expect(videoQuestPercent(quest({ video_target_seconds: 0 }))).toBe(0);
  });

  it('advances the reported timestamp and caps it at the target', () => {
    const active = quest({ video_progress_seconds: 100 });
    expect(nextVideoTimestamp(active, 30)).toBe(130);
    expect(nextVideoTimestamp(active, 10_000)).toBe(900);
    expect(nextVideoTimestamp(active, -5)).toBe(100);
    expect(nextVideoTimestamp(quest({ video_target_seconds: 0, video_progress_seconds: 10 }), 5)).toBe(15);
  });
});

describe('describeExpiry', () => {
  const now = Date.parse('2026-12-30T12:00:00Z');

  it('handles missing and invalid values', () => {
    expect(describeExpiry(null, now)).toBe('No expiry');
    expect(describeExpiry('not-a-date', now)).toBe('No expiry');
  });

  it('reports expired and remaining time', () => {
    expect(describeExpiry('2026-12-30T11:59:00Z', now)).toBe('Expired');
    expect(describeExpiry('2026-12-30T12:00:30Z', now)).toBe('Ends in <1m');
    expect(describeExpiry('2026-12-30T12:42:00Z', now)).toBe('Ends in 42m');
    expect(describeExpiry('2026-12-30T17:05:00Z', now)).toBe('Ends in 5h 5m');
    expect(describeExpiry('2027-01-02T15:00:00Z', now)).toBe('Ends in 3d 3h');
  });
});
