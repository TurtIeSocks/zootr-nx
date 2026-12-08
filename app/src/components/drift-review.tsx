import { RotateCcw } from "lucide-react";
import { type ReactNode, useState } from "react";
import type { Summary } from "@/bindings";
import { ChangeList } from "@/components/change-list";
import { Button } from "@/components/ui/button";
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@/components/ui/popover";
import type { PaneChange } from "@/lib/drift";
import { nameOf } from "@/lib/format";
import { useScope } from "@/lib/scope";
import type { Change } from "@/lib/settings";
import {
  DEFAULTS_FROM,
  driftSince,
  takeDraft,
  useDriftBase,
  useDriftFrom,
  useSeeds,
} from "@/stores/seeds";

/** What a draft differs in, and from what. */
export interface DriftView {
  changes: Change[];
  panes: PaneChange[];
  /** The seed it's measured from, or null for the defaults. */
  base: Summary | null;
  /** The base in words: "the last seed", or the defaults'. */
  from: string;
}

/** Props for {@link DriftReview}. */
interface DriftReviewProps {
  /** What differs, where it isn't the installed seed's: a run's. */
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
  const [changes] = useSeeds.usePath("drift");
  const [panes] = useSeeds.usePath("paneDrift");
  const installed = useDriftBase();
  const base = drift ? drift.base : installed;
  const from = useDriftFrom();
  const words = drift?.from ?? from;
  const scope = useScope();
  const restore =
    words === DEFAULTS_FROM
      ? "Back to the Defaults"
      : drift
        ? "Back to This Seed"
        : "Back to the Last Seed";
  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>{children}</PopoverTrigger>
      <PopoverContent align="end" side={side} className="w-[360px] p-3">
        <p className="type-overline pb-1">
          Changed {driftSince(words)} {(base && nameOf(base)) || words}
        </p>
        <ChangeList
          changes={drift?.changes ?? changes}
          panes={drift?.panes ?? panes}
        />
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
