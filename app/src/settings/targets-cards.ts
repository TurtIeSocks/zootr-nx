import { create } from "zustand";
import { dotPath } from "zustand-dot";
import type { Finding, Target } from "@/bindings";
import { same } from "@/lib/api";
import type { RequestController } from "@/lib/request";
import {
  BLANK,
  type Draft,
  importedDraft,
  isEdited,
  namesVariable,
  problem,
  toDraft,
  toTarget,
} from "@/settings/targets-draft";
import { saveConfig, useConfig } from "@/stores/config";

/** The edits to the targets, kept while the page is away: each card's
 * draft and findings by the card's key, so a card reads only its own. Not
 * saved to disk: a restart drops them. */
interface Held {
  /** The saved targets the cards started from. */
  saved: Target[];
  /** The cards' keys in the order they show. A card keeps its key, and so
   * its state, when one before it goes. */
  keys: string[];
  /** Each card's draft. */
  drafts: Record<string, Draft>;
  /** What each card's last Check found, until its draft changes. */
  findings: Record<string, Finding[] | undefined>;
  /** The cards differ from the saved targets, worked out once as they
   * change so nothing compares them on every keystroke. */
  edited: boolean;
  /** Why the form couldn't be saved as it was. */
  invalid: string;
  /** What the last save changed on its own. */
  notes: string[];
}

let lastKey = 0;

/** The cards of `saved`, as a start. */
function started(saved: Target[]) {
  const keys = saved.map(() => String(++lastKey));
  const drafts: Record<string, Draft> = {};
  saved.forEach((t, i) => {
    drafts[keys[i] as string] = toDraft(t);
  });
  return {
    saved,
    keys,
    drafts,
    findings: {} as Held["findings"],
    edited: false,
    invalid: "",
  };
}

const useHeld = create<Held>()(
  dotPath((): Held => ({ ...started([]), notes: [] })),
);

/** The cards' drafts in order, read in a handler. */
const draftsOf = (s: Held) => s.keys.map((k) => s.drafts[k] as Draft);

/** The cards after a change, with whether they differ from the saved
 * targets worked out. */
const changed = (
  s: Held,
  keys: string[],
  drafts: Record<string, Draft>,
  findings: Record<string, Finding[] | undefined>,
): Partial<Held> => ({
  keys,
  drafts,
  findings,
  edited: isEdited(
    s.saved,
    keys.map((k) => drafts[k] as Draft),
  ),
});

/** Puts the cards back to the saved targets. */
export const resetCards = () =>
  useHeld.setState(started(useConfig.getState().config.targets));

/** Drops the edits and the notes. */
export const dropTargetsDraft = () => {
  resetCards();
  useHeld.setPath("notes", []);
};

// Saved targets that change start the cards again; a reload of the same
// ones keeps the edits.
useConfig.subscribePath("config.targets", (targets) => {
  if (!same(targets, useHeld.getState().saved)) resetCards();
});

/** Adds a card holding `draft`. */
function addDraft(draft: Draft) {
  const key = String(++lastKey);
  useHeld.setState((s) =>
    changed(s, [...s.keys, key], { ...s.drafts, [key]: draft }, s.findings),
  );
}

/** Adds a blank card. */
export const addCard = () => addDraft(BLANK);

/** Adds a card for an imported target, its name made unique. */
export const importCard = (t: Target) =>
  addDraft(importedDraft(draftsOf(useHeld.getState()), t));

/** Changes the fields of card `key`, and drops what its Check found. */
export const changeCard = (key: string, patch: Partial<Draft>) =>
  useHeld.setState((s) =>
    changed(
      s,
      s.keys,
      { ...s.drafts, [key]: { ...(s.drafts[key] as Draft), ...patch } },
      { ...s.findings, [key]: undefined },
    ),
  );

/** Keeps what a Check found on card `key`. */
export const checkCard = (key: string, found: Finding[]) =>
  useHeld.setPath(`findings.${key}`, found);

/** Removes card `key`. */
export const removeCard = (key: string) =>
  useHeld.setState((s) => {
    const { [key]: _draft, ...drafts } = s.drafts;
    const { [key]: _found, ...findings } = s.findings;
    return changed(
      s,
      s.keys.filter((k) => k !== key),
      drafts,
      findings,
    );
  });

/** Saves the cards as the targets, through `run` so the request shows it
 * running. The saved targets that result start the cards again. */
export function saveCards(run: RequestController["run"]) {
  const drafts = draftsOf(useHeld.getState());
  const bad = problem(drafts);
  useHeld.setPath("invalid", bad);
  if (bad) return;
  const next = drafts.map(toTarget);
  const picked = useConfig.getPath("config.picked");
  run(async () => {
    const notes = await saveConfig({
      targets: next,
      picked: next.some((t) => t.name === picked)
        ? picked
        : (next[0]?.name ?? null),
    });
    useHeld.setPath("notes", notes);
  });
}

/** Whether a card names a variable, read once as the page opens so typing
 * one doesn't spring the Variables section open. */
export const namesAVariable = () => {
  const s = useHeld.getState();
  return s.keys.some((k) => namesVariable(s.drafts[k] as Draft));
};

/** The cards' keys, in order. */
export const useCardKeys = () => useHeld.usePath("keys")[0];

/** Card `key`'s draft. */
export const useCardDraft = (key: string) =>
  useHeld.usePath(`drafts.${key}`)[0];

/** What card `key`'s last Check found. */
export const useCardFindings = (key: string) =>
  useHeld.usePath(`findings.${key}`)[0];

/** What the last save changed on its own. */
export const useSaveNotes = () => useHeld.usePath("notes")[0];

/** Why the form couldn't be saved as it was. */
export const useInvalid = () => useHeld.usePath("invalid")[0];

/** Whether the targets hold edits not saved yet. */
export const useTargetsEdited = () => useHeld.usePath("edited")[0];
