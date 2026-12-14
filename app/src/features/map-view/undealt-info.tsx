import { X } from "lucide-react";
import type { Row } from "@/bindings";
import { Button } from "@/components/ui/button";
import { areaOf, nameOf } from "@/lib/checks/rows";
import { KINDS } from "@/lib/map/check-kinds";
import { useChecks } from "@/stores/checks";

/** Props for {@link UndealtInfo}. */
interface UndealtInfoProps {
  row: Row;
  /** Given, a close button in its heading calls it. */
  onClose?: () => void;
}

/** A check the seed didn't deal, in dev mode: its name, and why it has
 * no status. */
export function UndealtInfo({ row, onClose }: UndealtInfoProps) {
  const { spot } = row;
  const kind = spot.kind ? KINDS[spot.kind].label : null;

  return (
    <>
      <div className="flex items-center gap-2 font-medium">
        <span>{nameOf(row)}</span>
        <span className="text-ink-muted text-xs">Not dealt</span>
        {onClose && (
          <Button
            size="icon-sm"
            variant="ghost"
            className="-my-1.5 -mr-1 ml-auto size-6"
            aria-label="Close check detail"
            onClick={onClose}
          >
            <X />
          </Button>
        )}
      </div>
      <WhyUndealt />
      <p className="mt-1 text-ink-muted">
        <span className="text-ink-faint">Where: </span>
        <span className="font-medium text-ink">
          {[areaOf(row), kind].filter(Boolean).join(" · ")}
        </span>
      </p>
      <p className="mt-1 text-ink-muted">
        <span className="text-ink-faint">Vanilla: </span>
        <span className="font-medium text-ink">
          {spot.item_name || spot.vanilla}
        </span>
      </p>
    </>
  );
}

/** Why the check has no status: the seed left it out, or there's no seed.
 * It subscribes to whether the run has one. */
function WhyUndealt() {
  const seeded = useChecks((s) => s.id !== null);

  return (
    <p className="mt-1 text-ink-muted">
      {seeded
        ? "The run's seed didn't deal this check: a setting leaves it out."
        : "The run has no seed yet, so no check has a status."}
    </p>
  );
}
