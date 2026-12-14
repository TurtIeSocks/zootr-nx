import type { PlandoCheck, PlandoOptions } from "@/bindings";
import { MapCard, type MapCardProps } from "@/features/map-view";
import type { Plando } from "@/lib/plando";
import { NeedsSetting } from "@/routes/settings/needs-setting";
import { PinItem } from "@/routes/settings/pin-item";

/** Props for {@link PlandoCard}. */
interface PlandoCardProps extends MapCardProps {
  check: PlandoCheck | undefined;
  /** Clicked, so it offers the item picker, where hovered it only shows. */
  pinned: boolean;
  plando: Plando;
  options: PlandoOptions;
}

/** A check in a card beside its pin: where it is, what it held, and once
 * clicked, the item to pin there. */
export function PlandoCard({
  check,
  pinned,
  plando,
  options,
  ...card
}: PlandoCardProps) {
  if (!check) return null;

  const actor = plando[check.hash];
  const name = options.items.find((i) => i.actor === actor)?.name ?? actor;

  return (
    <MapCard
      {...card}
      label={pinned ? "Plando check" : "Plando check preview"}
      className="flex w-96 flex-col gap-2"
    >
      <div>
        <p className="font-semibold">{check.place}</p>
        <p className="text-ink-muted text-xs">
          {check.area} · Vanilla: {check.vanilla}
        </p>
      </div>
      {!pinned ? (
        <p>{name ? `Pinned: ${name}` : "Free: the seed picks its item"}</p>
      ) : check.needs ? (
        <NeedsSetting setting={check.needs} />
      ) : (
        <PinItem
          key={check.hash}
          check={check}
          current={name}
          options={options}
        />
      )}
    </MapCard>
  );
}
