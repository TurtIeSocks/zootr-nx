import { useNow } from "@/features/generate/use-now";
import type { StepRow } from "@/stores/seeds";

/** How long a step runs before its hint shows, in milliseconds. */
const HINT_AFTER = 10_000;

/** Why a step that runs long may be slow, where something helps. */
function hint(row: StepRow) {
  if (row.step === "dump" && row.detail.startsWith("extracting")) {
    return "A first run extracts about 230 MB of the dump once. Later seeds reuse it.";
  }
}

/** Props for {@link StepHint}. */
interface StepHintProps {
  row: StepRow;
  /** It's the step running now. */
  ticking: boolean;
}

/** The hint under a step that has run long. Redraws with the clock. */
export function StepHint({ row, ticking }: StepHintProps) {
  const now = useNow(ticking);

  const text =
    ticking && now - row.started > HINT_AFTER ? hint(row) : undefined;

  if (!text) return null;

  return <span className="pl-5.5 text-ink-muted">{text}</span>;
}
