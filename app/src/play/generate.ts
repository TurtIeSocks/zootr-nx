import type { KeyboardEvent } from "react";
import { isShareCode } from "@/lib/format";
import { useRoute } from "@/stores/route";
import { generateRun } from "@/stores/run-play";
import { useSeeds } from "@/stores/seeds";
import { useUi } from "@/stores/ui";

/** The digits in `text`: a seed is a whole number, and a run builds with
 * its own settings, so a share code has no place in the box. */
export const digits = (text: string) =>
  isShareCode(text) ? "" : text.replace(/\D/g, "");

/** Generates run `id`'s seed from the typed one. Does nothing when `blocked`
 * says why it can't: a blocked button opens where that's fixed itself
 * (WhyButton's `onWhy`). */
export function generateTyped(id: string, blocked: string) {
  if (!blocked)
    void generateRun(id, digits(useUi.getPath("newSeed.seed")) || null);
}

/** ⌘↵ generates the open run's seed: the keydown of the card that holds its
 * seed box. */
export function generateKey(e: KeyboardEvent) {
  if (e.key !== "Enter" || !(e.metaKey || e.ctrlKey)) return;
  const { run } = useRoute.getState();
  const { blocked, busy } = useSeeds.getState();
  if (busy || run === null) return;
  e.preventDefault();
  generateTyped(run, blocked);
}
