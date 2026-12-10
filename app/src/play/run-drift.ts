import type { RunRow } from "@/bindings";
import { useDraftOf } from "@/stores/draft";
import { type DriftView, measure } from "@/stores/scope-drift";

/** What run `row`'s own draft differs from its seed in, whatever scope is
 * around the caller: Home's Continue card sits in Global. Nothing before
 * it has one: drift means only "changed since this seed". */
export const useRunDrift = (row: RunRow): DriftView =>
  useDraftOf(row.run.id, (s) => measure(s.schema, s.config, row));
