import { MapCard, type MapCardProps } from "@/features/map-view/map-card";
import type { Said } from "@/features/map-view/marks";

/** Props for {@link SaidCard}. */
interface SaidCardProps extends MapCardProps {
  label: string;
  said: Said;
}

/** A mark's card: its blocks, each's first line its title. */
export function SaidCard({ said, ...card }: SaidCardProps) {
  return (
    <MapCard {...card} className="flex w-80 flex-col gap-2">
      {said.map(([title, ...rest], i) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: a card's blocks keep their order
        <div key={i}>
          <p className="font-semibold">{title}</p>
          {rest.map((line, j) => (
            // biome-ignore lint/suspicious/noArrayIndexKey: a block's lines keep their order
            <p key={j} className="text-ink-muted">
              {line}
            </p>
          ))}
        </div>
      ))}
    </MapCard>
  );
}
