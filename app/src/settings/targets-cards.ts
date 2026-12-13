import { create } from "zustand";
import { dotPath } from "zustand-dot";
import type { Finding, Target } from "@/bindings";
import { same } from "@/lib/api";
import type { RequestController } from "@/lib/request";
import {
  BLANK,
  type Draft,
  type DraftField,
  importedDraft,
  isEdited,
  isSaved,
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
  /** Whether each card is what's saved under its name, worked out when
   * the card changes, so its Copy and Download needn't compare on every
   * stroke. */
  kept: Record<string, boolean>;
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
  const kept: Record<string, boolean> = {};
  saved.forEach((t, i) => {
    const key = keys[i] as string;
    drafts[key] = toDraft(t);
    kept[key] = isSaved(saved, drafts[key]);
  });
  return {
    saved,
    keys,
    drafts,
    kept,
    findings: {} as Held["findings"],
    edited: false,
    invalid: "",
  };
}

const useHeld = create<Held>()(
  dotPath(
    (): Held => ({
      ...started(useConfig.getState().config.targets),
      notes: [],
    }),
  ),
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
  kept: Record<string, boolean>,
): Partial<Held> => ({
  keys,
  drafts,
  findings,
  kept,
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

/** Forgets what the page said last, as it goes: the save notes and why
 * Save refused. The edits stay. */
export const leaveTargets = () => useHeld.setState({ notes: [], invalid: "" });

/** Adds a card holding `draft`. */
function addDraft(draft: Draft) {
  const key = String(++lastKey);
  useHeld.setState((s) =>
    changed(s, [...s.keys, key], { ...s.drafts, [key]: draft }, s.findings, {
      ...s.kept,
      [key]: isSaved(s.saved, draft),
    }),
  );
}

/** Adds a blank card. */
export const addCard = () => addDraft(BLANK);

/** Adds a card for an imported target, its name made unique. */
export const importCard = (t: Target) =>
  addDraft(importedDraft(draftsOf(useHeld.getState()), t));

/** Changes the fields of card `key`, and drops what its Check found. */
export const changeCard = (key: string, patch: Partial<Draft>) =>
  useHeld.setState((s) => {
    const draft = { ...(s.drafts[key] as Draft), ...patch };
    return changed(
      s,
      s.keys,
      { ...s.drafts, [key]: draft },
      { ...s.findings, [key]: undefined },
      { ...s.kept, [key]: isSaved(s.saved, draft) },
    );
  });

/** Keeps what a Check found on card `key`, unless the card went while it
 * ran. */
export function checkCard(key: string, found: Finding[]) {
  if (useHeld.getState().keys.includes(key))
    useHeld.setPath(`findings.${key}`, found);
}

/** Removes card `key`. */
export const removeCard = (key: string) =>
  useHeld.setState((s) => {
    const { [key]: _draft, ...drafts } = s.drafts;
    const { [key]: _found, ...findings } = s.findings;
    const { [key]: _kept, ...kept } = s.kept;
    return changed(
      s,
      s.keys.filter((k) => k !== key),
      drafts,
      findings,
      kept,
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

/** Field `field` of card `key`'s draft. */
export const useCardField = (key: string, field: keyof Draft) =>
  useHeld.usePath(`drafts.${key}.${field}`)[0];

/** Whether card `key` is what's saved under its name. */
export const useCardSaved = (key: string) => useHeld.usePath(`kept.${key}`)[0];

/** Whether card `key` fills any of `fields`, read in a handler or once as
 * the card opens. */
export const cardFills = (key: string, fields: DraftField[]) =>
  fields.some((f) => useHeld.getState().drafts[key]?.[f.key] !== "");

/** The target card `key` would save as, read in a handler. */
export const cardTarget = (key: string) =>
  toTarget(useHeld.getState().drafts[key] as Draft);

/** What card `key`'s last Check found. */
export const useCardFindings = (key: string) =>
  useHeld.usePath(`findings.${key}`)[0];

/** What the last save changed on its own. */
export const useSaveNotes = () => useHeld.usePath("notes")[0];

/** Why the form couldn't be saved as it was. */
export const useInvalid = () => useHeld.usePath("invalid")[0];

/** Whether the targets hold edits not saved yet. */
export const useTargetsEdited = () => useHeld.usePath("edited")[0];
