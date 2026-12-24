import { Lock, LockOpen } from "lucide-react";
import { TipButton } from "@/components/tip-button";
import { toggleLock } from "@/lib/colors";
import { useBusy } from "@/lib/request";
import { useSaveDraft } from "@/lib/use-save-config";
import { useConfig } from "@/stores/config";

/** Props for {@link LockButton}. */
interface LockButtonProps {
  /** The palette's id, the season's or the lights'. */
  id: string;
  label: string;
}

/** Locks a row of the page against Randomize and Reset. Subscribes to the
 * lock and the request. */
export function LockButton({ id, label }: LockButtonProps) {
  const locked = useConfig((s) => s.config.color_locks.includes(id));

  const store = useSaveDraft();
  const busy = useBusy();

  return (
    <TipButton
      label={`Lock ${label}`}
      tip={locked ? "Unlock" : "Lock against Randomize and Reset"}
      size="icon"
      variant="ghost"
      pressed={locked}
      disabled={busy}
      onClick={() => store(toggleLock(id))}
    >
      {locked ? <Lock /> : <LockOpen className="text-ink-faint" />}
    </TipButton>
  );
}
