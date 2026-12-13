import type { LucideIcon } from "lucide-react";
import type { Section } from "@/bindings";
import { GhostIconButton } from "@/components/buttons/ghost";
import { inSection, type Move, move, TITLES } from "@/lib/items/layout";
import { setSections, useItems } from "@/stores/items";

/** Props for {@link MoveButton}. */
interface MoveButtonProps {
  section: Section;
  move: Move;
  icon: LucideIcon;
  /** Its label, `{}` standing for the section's title. */
  label: string;
}

/** Moves or resizes the section, disabled where it can't go. Subscribes
 * to the sections' layout and how many tiles this one holds, which bounds
 * its width. */
export function MoveButton({
  section,
  move: m,
  icon: Icon,
  label,
}: MoveButtonProps) {
  const sections = useItems((s) => s.options.sections);
  const slots = useItems((s) => inSection(s.cells, section).length);
  const next = move(sections, section, m, slots);
  return (
    <GhostIconButton
      aria-label={label.replace("{}", TITLES[section])}
      disabled={!next}
      onClick={() => next && setSections(next)}
    >
      <Icon />
    </GhostIconButton>
  );
}
