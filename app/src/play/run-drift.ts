import type { RunRow } from "@/bindings";
import { useDraft } from "@/stores/draft";
import { type DriftView, measure } from "@/stores/scope-drift";

/** What the open run's draft differs from its seed in. Nothing before it
 * has one: drift means only "changed since this seed". */
export const useRunDrift = (row: RunRow): DriftView =>
  useDraft((s) => measure(s.schema, s.config, row));
