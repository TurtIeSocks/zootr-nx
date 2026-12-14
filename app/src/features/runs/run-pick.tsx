import { useMemo } from "react";
import { Pick } from "@/features/runs/pick";
import {
  changesFromBase,
  changeWords,
  runSource,
} from "@/features/runs/source-counts";
import { useConfig, useDevTools } from "@/stores/config";
import { useRunDrafts } from "@/stores/draft";
import { listed, useRuns } from "@/stores/runs";

/** The playthroughs to copy, each with its count of changes. Subscribes to
 * the playthroughs, their drafts and the schema they are priced by. */
export function RunPick({
  value,
  onChange,
}: {
  value: string;
  onChange: (id: string) => void;
}) {
  const rows = useRuns((s) => s.rows);

  const devTools = useDevTools();

  const schema = useConfig((s) => s.schema);
  const drafts = useRunDrafts((s) => s.drafts);

  const options = useMemo(
    () =>
      listed(rows, devTools).map((r) => ({
        value: r.run.id,
        text: `${r.run.name} · ${changeWords(changesFromBase(schema, runSource(r, drafts)))}`,
      })),
    [schema, rows, devTools, drafts],
  );

  return (
    <Pick
      label="Playthrough"
      value={value}
      onChange={onChange}
      options={options}
    />
  );
}
