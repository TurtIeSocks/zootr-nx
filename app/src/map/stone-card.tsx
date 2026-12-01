import type { Stone } from "@/bindings";
import { ReadButton } from "@/checks/hint-rows";
import { stoneText } from "@/checks/stones";
import { RequestError } from "@/components/request-error";
import { RequestProvider } from "@/lib/request-provider";
import { MapCard, type MapCardProps } from "@/map/map-card";

/** Props for {@link StoneCard}. */
interface StoneCardProps extends MapCardProps {
  stone: Stone | undefined;
}

/** A gossip stone in a card beside its mark: "Read it" until read, then its
 * hint and "Mark unread", or "Read in the game". */
export function StoneCard({ stone, ...card }: StoneCardProps) {
  if (!stone) return null;
  return (
    <MapCard
      {...card}
      label="Gossip stone"
      className="flex w-72 flex-col items-start gap-2"
    >
      <RequestProvider>
        {stone.hint ? (
          <p className="font-semibold text-ap-ink">{stoneText(stone.hint)}</p>
        ) : (
          <p className="font-semibold">Gossip stone</p>
        )}
        <ReadButton stone={stone} />
        <RequestError />
      </RequestProvider>
    </MapCard>
  );
}
