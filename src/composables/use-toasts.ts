import { ref } from 'vue';
import type { Toast, ToastType } from '@/types/types';

const MAX_TOASTS = 5;
const toasts = ref<Toast[]>([]);
let nextId = 1;

export function dismissToast(id: number) {
  toasts.value = toasts.value.filter((toast) => toast.id !== id);
}

export function pushToast(type: ToastType, message: string, duration = 4500) {
  const id = nextId++;
  const next = [...toasts.value, { id, type, message }];
  toasts.value = next.length > MAX_TOASTS ? next.slice(next.length - MAX_TOASTS) : next;
  if (duration > 0) {
    setTimeout(() => dismissToast(id), duration);
  }
  return id;
}

export function useToasts() {
  return { toasts, pushToast, dismissToast };
}
