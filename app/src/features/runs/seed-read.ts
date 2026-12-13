import { commands, type SharedBuild } from "@/bindings";
import { message } from "@/lib/api";
import { isShareCode } from "@/lib/format";
import { type ShareRead, useSeeds } from "@/stores/seeds";

/** What a seed box holds, as far as it can be told: nothing, a seed
 * number, a share string being read or read, or something that is neither. */
export type SeedRead =
  | { kind: "empty" }
  | { kind: "number"; seed: string }
  | { kind: "reading" }
  | { kind: "code"; shared: SharedBuild }
  | { kind: "bad"; error: string };

/** The share string `text` holds, or "" when it holds none. */
export const shareCode = (text: string) =>
  isShareCode(text.trim()) ? text.trim() : "";

/** What `text` is, given the store's read of its share string (if it holds
 * one): a number as it stands. */
export function seedReadOf(text: string, shared: ShareRead | undefined) {
  const trimmed = text.trim();
  if (!trimmed) return { kind: "empty" } satisfies SeedRead;
  if (shareCode(trimmed)) return shared ?? ({ kind: "reading" } as SeedRead);
  if (/^\d+$/.test(trimmed)) return { kind: "number", seed: trimmed } as const;
  return {
    kind: "bad",
    error: "A seed is a whole number or a share string",
  } as const;
}

/** Whether the box holds a seed that can be built. */
export const seedReady = (read: SeedRead) =>
  read.kind === "number" || read.kind === "code";

/** Keeps `read` as the store's read of share string `code`, a plain key:
 * a string can hold a dot, which a path would split on. */
const keep = (code: string, read: ShareRead) =>
  useSeeds.setState((s) => ({ shares: { ...s.shares, [code]: read } }));

/** Reads the share string `text` holds, if any, once: the backend is asked
 * the first time a string is typed (or after a failed read) and its answer kept in the seeds store
 * for every box that shows it. Call it where the text changes. */
export async function readShare(text: string) {
  const code = shareCode(text);
  if (!code) return;
  // A read that failed is tried again when the string is typed again.
  const had = useSeeds.getState().shares[code];
  if (had && had.kind !== "bad") return;
  keep(code, { kind: "reading" });
  try {
    const r = await commands.shareSettings(code);
    keep(
      code,
      r.status === "ok"
        ? { kind: "code", shared: r.data }
        : { kind: "bad", error: r.error },
    );
  } catch (e) {
    keep(code, { kind: "bad", error: message(e) });
  }
}

/** The store's read of the share string `text` holds, raw. Subscribes to
 * that one string's read. */
export const useShareRead = (text: string) =>
  useSeeds((s) => s.shares[shareCode(text)]);

/** Whether `text` holds a seed that can be built. Subscribes to its share
 * string's read. */
export const useSeedReady = (text: string) =>
  useSeeds((s) => seedReady(seedReadOf(text, s.shares[shareCode(text)])));
