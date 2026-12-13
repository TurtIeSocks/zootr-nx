import { useMemo } from "react";
import { create } from "zustand";
import type { Finding, Target } from "@/bindings";
import { type Draft, isEdited, toDraft } from "@/settings/targets-draft";
import { useConfig } from "@/stores/config";

/** A draft with a key of its own, so its card keeps its state when one
 * before it goes. */
export interface Card {
  key: number;
  draft: Draft;
  /** What the last Check found, until the draft changes. */
  findings?: Finding[];
}

let lastKey = 0;

/** A draft with a new key. */
export const keyed = (draft: Draft): Card => ({ key: ++lastKey, draft });

/** The saved targets as keyed drafts. */
export const cardsOf = (targets: Target[]) =>
  targets.map((t) => keyed(toDraft(t)));

/** The edits to the targets, kept while the page is away. Not saved to
 * disk: a restart drops them. */
interface Held {
  /** The saved targets the edits started from, as JSON. */
  base?: string;
  cards?: Card[];
  /** The cards differ from the saved targets, worked out once as they
   * change so the sidebar's dot needn't compare them on every keystroke. */
  edited?: boolean;
}

const useHeld = create<Held>()(() => ({}));

/** Drops the edits, so the cards start from the saved targets. */
export const dropTargetsDraft = () =>
  useHeld.setState({ base: undefined, cards: undefined, edited: undefined });

/** The draft cards of `targets`, a way to change them and a way to start
 * over. They outlive the page, and saved targets that change drop them. */
export function useCards(targets: Target[]) {
  const base = JSON.stringify(targets);
  const held = useHeld((s) => (s.base === base ? s.cards : undefined));
  // biome-ignore lint/correctness/useExhaustiveDependencies: keyed by `base`
  const fresh = useMemo(() => cardsOf(targets), [base]);
  const cards = held ?? fresh;
  const set = (update: (cards: Card[]) => Card[]) => {
    const now = useHeld.getState();
    const from = now.base === base && now.cards ? now.cards : cards;
    const next = update(from);
    useHeld.setState({
      base,
      cards: next,
      edited: isEdited(
        targets,
        next.map((c) => c.draft),
      ),
    });
  };
  return [cards, set, dropTargetsDraft] as const;
}

/** Whether the targets hold edits not saved yet. */
export function useTargetsEdited() {
  const [targets] = useConfig.usePath("config.targets");
  const base = useMemo(() => JSON.stringify(targets), [targets]);
  return useHeld((s) => s.base === base && s.edited === true);
}
