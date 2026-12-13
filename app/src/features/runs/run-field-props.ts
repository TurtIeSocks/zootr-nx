import type { RunDraft } from "@/features/runs/run-draft";

/** Props shared by the fields: the draft they edit. */
export interface RunFieldProps {
  draft: RunDraft;
  onChange: (patch: Partial<RunDraft>) => void;
}
