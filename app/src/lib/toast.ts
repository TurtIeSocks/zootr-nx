import { useSyncExternalStore } from "react";
import { commands, type Level } from "@/bindings";
import { CommandError, message } from "@/lib/api";

/** How a toast looks and how long it stays. */
export type ToastKind = "error" | "success" | "info" | "progress";

/** A button on a toast. */
export interface ToastAction {
  label: string;
  run: () => void;
}

/** One toast as the host draws it. */
export interface ToastItem {
  id: string;
  kind: ToastKind;
  /** Its words. An error's details follow a blank line. */
  text: string;
  /** A progress toast's step line. */
  step?: string;
  /** How far a progress toast is, 0 to 1. */
  fraction?: number;
  action?: ToastAction;
  /** A click on the toast itself. */
  onOpen?: () => void;
  /** Stays until it's closed or acted on, as an error does. */
  lasting?: boolean;
  /** When it was shown, in milliseconds. Show in Logs finds its line by it. */
  at?: number;
}

/** Most toasts shown at once. The oldest go first. */
export const MAX_TOASTS = 3;

/** How long a success or info toast stays, in milliseconds. */
export const SHOWN_MS = 5000;

let items: ToastItem[] = [];
const listeners = new Set<() => void>();
let next = 0;

function set(update: ToastItem[]) {
  items = update.slice(0, MAX_TOASTS);
  for (const listener of listeners) listener();
}

/** Shows `item`, newest on top, in place of a toast with its id. */
function show(item: ToastItem) {
  const at = items.findIndex((t) => t.id === item.id);
  if (at < 0) set([item, ...items]);
  else set(items.map((t, i) => (i === at ? item : t)));
  return item.id;
}

/** Writes a toast's line to the app log. Never throws. */
function log(level: Level, text: string) {
  try {
    void commands.appLogWrite(level, text, null).catch(() => {});
  } catch {
    // No backend to write to.
  }
}

/** Writes `e` to the app log, for a failure that isn't shown. A backend
 * command's error is skipped: the backend wrote it already. */
export function logError(e: unknown, context?: string) {
  if (e instanceof CommandError) return;
  const text = message(e);
  log("error", context ? `${context}: ${text}` : text);
}

const newId = () => `toast-${next++}`;

/** The toasts on screen now, newest first. */
export const toasts = () => items;

/** Reads the toasts on screen, newest first. */
export const useToasts = () =>
  useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => void listeners.delete(listener);
    },
    () => items,
  );

/** Options of a toast. */
export interface ToastOptions {
  /** Replaces the toast with this id, such as a progress one. */
  id?: string;
  action?: ToastAction;
  /** A click on the toast itself. */
  onOpen?: () => void;
  /** Stays until it's closed or acted on, as an error does. */
  lasting?: boolean;
}

/** What a progress toast says. */
export interface Progress {
  id: string;
  text: string;
  step?: string;
  fraction?: number;
  /** Stop, while the work can stop. */
  action?: ToastAction;
  onOpen?: () => void;
}

/** Shows what happened: an error stays until dismissed, success and info
 * go after a few seconds, progress while its work runs. */
export const toast = {
  /** A failure. `e` is an error or its words, with details after a blank
   * line. Written to the app log unless a backend command failed. */
  error(e: unknown, options: ToastOptions = {}) {
    logError(e);
    const id = options.id ?? newId();
    return show({
      ...options,
      id,
      kind: "error",
      text: message(e),
      at: Date.now(),
    });
  },
  /** Something worked. Written to the app log. */
  success(text: string, options: ToastOptions = {}) {
    log("info", text);
    const id = options.id ?? newId();
    return show({ ...options, id, kind: "success", text });
  },
  /** Something to know. Written to the app log. */
  info(text: string, options: ToastOptions = {}) {
    log("info", text);
    const id = options.id ?? newId();
    return show({ ...options, id, kind: "info", text });
  },
  /** Work under way, replaced by its result with the same id. Not written
   * to the app log: its result is. */
  progress(progress: Progress) {
    return show({ ...progress, kind: "progress" });
  },
  /** Takes a toast off the screen. */
  dismiss(id: string) {
    if (items.some((t) => t.id === id)) set(items.filter((t) => t.id !== id));
  },
  /** Takes every toast off the screen. */
  clear() {
    set([]);
  },
};
