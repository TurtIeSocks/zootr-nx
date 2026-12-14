import { RotateCcw } from "lucide-react";
import { type ReactNode, useState } from "react";
import { GhostButton } from "@/components/buttons/ghost";
import { ChangeList } from "@/components/change-list";
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@/components/ui/popover";
import { nameOf } from "@/lib/format";
import { useScope } from "@/lib/scope";
import {
  DEFAULTS_FROM,
  type DriftView,
  driftSince,
  useScopeDrift,
} from "@/stores/scope-drift";
import { takeDraft } from "@/stores/seeds";

/** Props for {@link DriftReview}. */
interface DriftReviewProps {
  /** What differs, where it isn't the scope's own: a run's from its
   * defaults. */
  drift?: DriftView;
  /** The button that opens it. */
  children: ReactNode;
  /** Where it opens: the bar's floats at the foot, so it opens above. */
  side?: "top" | "bottom";
}

/** Every difference by group, and a way back to what drift measures
 * from: Review, on the drift bar and on Play's pill. */
export function DriftReview({ children, side, drift }: DriftReviewProps) {
  const [open, setOpen] = useState(false);

  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>{children}</PopoverTrigger>
      <PopoverContent align="end" side={side} className="w-[360px] p-3">
        <ReviewBody drift={drift} close={() => setOpen(false)} />
      </PopoverContent>
    </Popover>
  );
}

/** What the popover reviews: the drift it was handed, else the scope's
 * own. */
function useReviewed(drift?: DriftView) {
  const own = useScopeDrift();

  return drift ?? own;
}

/** The open popover's changes and the way back, each part subscribing to
 * the drift for itself. */
function ReviewBody({
  drift,
  close,
}: {
  drift?: DriftView;
  close: () => void;
}) {
  return (
    <>
      <ReviewTitle drift={drift} />
      <ReviewChanges drift={drift} />
      <div className="-mx-3 my-2.5 h-px bg-line" />
      <div className="flex justify-end">
        <RestoreButton drift={drift} close={close} />
      </div>
    </>
  );
}

/** Says what the drift is measured from. Subscribes to the drift. */
function ReviewTitle({ drift }: { drift?: DriftView }) {
  const { base, from: words } = useReviewed(drift);

  return (
    <p className="type-overline pb-1">
      Changed {driftSince(words)} {(base && nameOf(base)) || words}
    </p>
  );
}

/** Lists what differs. Subscribes to the drift. */
function ReviewChanges({ drift }: { drift?: DriftView }) {
  const { changes, panes } = useReviewed(drift);

  return <ChangeList changes={changes} panes={panes} />;
}

/** Takes the draft back to what the drift is measured from. Subscribes to
 * the drift, for its wording. */
function RestoreButton({
  drift,
  close,
}: {
  drift?: DriftView;
  close: () => void;
}) {
  const { base, from: words } = useReviewed(drift);
  const scope = useScope();

  return (
    <GhostButton
      onClick={() => {
        close();
        takeDraft(scope, base);
      }}
    >
      <RotateCcw />
      {words === DEFAULTS_FROM ? "Back to the Defaults" : "Back to This Seed"}
    </GhostButton>
  );
}
