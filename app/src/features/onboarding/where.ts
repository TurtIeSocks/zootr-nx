import type { Finding, Target } from "@/bindings";
import { importedDraft, toDraft } from "@/features/targets";
import { useConfig } from "@/stores/config";
import { useSetup, type Where } from "@/stores/setup";

/** Changes the where step's work. */
export const patchWhere = (patch: Partial<Where>) =>
  useSetup.setState((s) => ({ where: { ...s.where, ...patch } }));

/** Whether `findings` hold no warning. */
export const clean = (findings: Finding[]) =>
  !findings.some((f) => f.mark === "warn");

/** The saved targets as drafts, to number a new name past. */
const savedDrafts = () => useConfig.getState().config.targets.map(toDraft);

/** Fills the form in from `target`, with what the folder pick couldn't tell. */
export const fill = (target: Target, note = "") =>
  patchWhere({
    draft: importedDraft(savedDrafts(), target),
    note,
    added: null,
    findings: null,
  });
