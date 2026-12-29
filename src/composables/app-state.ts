import { ref, shallowRef } from 'vue';

export const Pages = {
  HOME: 'home',
  PLAYGROUND: 'playground',
} as const;
export type Pages = (typeof Pages)[keyof typeof Pages];

export type LogType = 'info' | 'error' | 'warning' | 'debug';

export interface AppLogObject {
  type: LogType;
  message: string;
  timestamp: Date;
}

const MAX_LOGS = 500;

const page = ref<Pages>(Pages.HOME);
const logs = shallowRef<AppLogObject[]>([]);

export function setPage(newPage: Pages) {
  page.value = newPage;
}

export function addLog(type: LogType, message: string): void;
export function addLog(message: string): void;
export function addLog(typeOrMessage: string, maybeMessage?: string): void {
  const isExplicitType =
    maybeMessage !== undefined && ['info', 'error', 'warning', 'debug'].includes(typeOrMessage);
  const type = (isExplicitType ? typeOrMessage : 'info') as LogType;
  const message = isExplicitType ? maybeMessage! : typeOrMessage;
  const next = [...logs.value, { type, message, timestamp: new Date() }];
  logs.value = next.length > MAX_LOGS ? next.slice(next.length - MAX_LOGS) : next;
}

export function clearLogs() {
  logs.value = [];
}

export function useGlobalState() {
  return { page, setPage, logs, addLog, clearLogs };
}
