import type { RunRow } from "@/bindings";

/** Props for {@link RunDialog}. */
export interface RunDialogProps {
  row: RunRow;
  open: boolean;
  onClose: () => void;
}
