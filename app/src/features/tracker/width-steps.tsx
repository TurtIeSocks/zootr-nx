import { Minus, Plus } from "lucide-react";
import type { Placement } from "@/bindings";
import { Divider } from "@/features/tracker/divider";
import { MoveButton } from "@/features/tracker/move-button";
import { useItems } from "@/stores/items";

/** The width stepper on a section's toolbar, with the rule after it.
 * None while the section keeps its width (it is laid out in rows), so it
 * subscribes to whether any of its cells has a row. */
export function WidthSteps({
  placement: { section, width },
}: {
  placement: Placement;
}) {
  const fixed = useItems((s) =>
    s.cells.some((c) => c.section === section && !c.hidden && c.row),
  );

  if (fixed) return null;

  return (
    <>
      <MoveButton
        section={section}
        move="narrower"
        icon={Minus}
        label="Narrower {}"
      />
      <span className="w-5 text-center text-ink-muted text-xs tabular-nums">
        {width}
      </span>
      <MoveButton section={section} move="wider" icon={Plus} label="Wider {}" />
      <Divider />
    </>
  );
}
