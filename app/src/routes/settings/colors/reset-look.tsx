import { RotateCcw } from "lucide-react";
import { TipButton } from "@/components/tip-button";
import { NO_PANES } from "@/lib/drift";
import { useBusy } from "@/lib/request";
import { useSaveDraft } from "@/lib/use-save-config";
import { useDraft } from "@/stores/draft";

/** Props for {@link ResetLook}. */
interface ResetLookProps {
  /** The draft's field the row sets. */
  field: "season" | "christmas_lights";
  label: string;
}

/** Puts one of the world's looks back to vanilla. Subscribes to whether it's
 * off it and the request. */
export function ResetLook({ field, label }: ResetLookProps) {
  const vanilla = useDraft((s) => s.config[field] === NO_PANES[field]);

  const store = useSaveDraft();
  const busy = useBusy();

  return (
    <TipButton
      label={`Reset ${label}`}
      tip="Back to vanilla"
      size="icon"
      variant="ghost"
      disabled={busy || vanilla}
      onClick={() => store(() => ({ [field]: NO_PANES[field] }))}
    >
      <RotateCcw />
    </TipButton>
  );
}
