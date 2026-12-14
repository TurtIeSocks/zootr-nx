import type { PlandoOptions } from "@/bindings";
import {
  useAnchor,
  useHovered,
  usePanel,
  usePanelStore,
} from "@/features/map-view";
import type { Plando } from "@/lib/plando";
import { PlandoCard } from "@/routes/settings/plando-card";

/** Props for {@link HoveredPlandoCard}. */
interface HoveredPlandoCardProps {
  /** The map's box, to find the pin in. */
  box: React.RefObject<HTMLElement | null>;
  plando: Plando;
  options: PlandoOptions;
}

/** The plando map's hovered check's card, beside its pin, which stays
 * while the pointer is on it. It subscribes to the map's own pick and to
 * the hover. */
export function HoveredPlandoCard({
  box,
  plando,
  options,
}: HoveredPlandoCardProps) {
  const { unhover, stay, leave } = usePanelStore().getState();
  const hovered = useHovered(usePanel((s) => s.own));
  const anchor = useAnchor(box, hovered);

  return (
    <PlandoCard
      check={options.checks.find((c) => c.hash === hovered)}
      anchor={anchor}
      pinned={false}
      plando={plando}
      options={options}
      onClose={unhover}
      onEnter={stay}
      onLeave={leave}
    />
  );
}
