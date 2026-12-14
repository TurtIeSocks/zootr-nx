import type { PlandoOptions } from "@/bindings";
import { useAnchor, usePanel, usePanelStore } from "@/features/map-view";
import type { Plando } from "@/lib/plando";
import { PlandoCard } from "@/routes/settings/plando-card";

/** Props for {@link PickedPlandoCard}. */
interface PickedPlandoCardProps {
  /** The map's box, to find the pin in. */
  box: React.RefObject<HTMLElement | null>;
  plando: Plando;
  options: PlandoOptions;
}

/** The plando map's picked check's card, beside its pin. It subscribes to
 * the map's own pick, which the Checks tab's doesn't share. */
export function PickedPlandoCard({
  box,
  plando,
  options,
}: PickedPlandoCardProps) {
  const store = usePanelStore();
  const picked = usePanel((s) => s.own);
  const anchor = useAnchor(box, picked);

  return (
    <PlandoCard
      check={options.checks.find((c) => c.hash === picked)}
      anchor={anchor}
      pinned
      plando={plando}
      options={options}
      onClose={() => store.setState({ own: null })}
    />
  );
}
