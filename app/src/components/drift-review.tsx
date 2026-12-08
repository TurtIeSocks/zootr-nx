import { RotateCcw } from "lucide-react";
import { type ReactNode, useState } from "react";
import { ChangeList } from "@/components/change-list";
import { Button } from "@/components/ui/button";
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
  const own = useScopeDrift();
  const { changes, panes, base, from: words } = drift ?? own;
  const scope = useScope();
  const restore =
    words === DEFAULTS_FROM ? "Back to the Defaults" : "Back to This Seed";
  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>{children}</PopoverTrigger>
      <PopoverContent align="end" side={side} className="w-[360px] p-3">
        <p className="type-overline pb-1">
          Changed {driftSince(words)} {(base && nameOf(base)) || words}
        </p>
        <ChangeList changes={changes} panes={panes} />
        <div className="-mx-3 my-2.5 h-px bg-line" />
        <div className="flex justify-end">
          <Button
            variant="ghost"
            size="sm"
            onClick={() => {
              setOpen(false);
              takeDraft(scope, base);
            }}
          >
            <RotateCcw />
            {restore}
          </Button>
        </div>
      </PopoverContent>
    </Popover>
  );
}
