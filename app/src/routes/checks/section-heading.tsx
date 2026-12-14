import { AreaHeading, AreaPills, type Fold } from "@/features/check-info";
import type { AreaHint } from "@/lib/checks/stones";
import { cn } from "@/lib/utils";
import type { Section } from "@/routes/checks/sections";
import { useChecks } from "@/stores/checks";

/** Props for {@link SectionHeading}. */
interface SectionHeadingProps {
  section: Section;
  /** It leads the list: no top border. */
  first: boolean;
  /** Its fold, when it offers one. */
  fold?: Fold;
}

/** A section's heading cell, with the read stones' hints for an area. */
export function SectionHeading({ section, first, fold }: SectionHeadingProps) {
  return (
    <AreaHeading
      name={section.name}
      fold={fold}
      done={section.done}
      total={section.total}
      inLogic={section.inLogic}
      className={cn(!first && "border-line-strong border-t")}
    >
      {section.area && <AreaHints area={section.name} />}
    </AreaHeading>
  );
}

/** An area with no read hints at it. */
const NO_HINTS: AreaHint[] = [];

/** The read stones' hints at `area`. The store keeps an area's list while
 * its hints read the same, so this redraws only when one changes. */
function AreaHints({ area }: { area: string }) {
  const hints = useChecks((s) => s.areaHints[area] ?? NO_HINTS);

  return <AreaPills hints={hints} />;
}
