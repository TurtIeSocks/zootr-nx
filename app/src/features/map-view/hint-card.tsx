import type { HintSource } from "@/bindings";
import { ReadButton, SaidLines } from "@/features/check-info";
import { MapCard, type MapCardProps } from "@/features/map-view/map-card";
import { RequestProvider } from "@/lib/request-provider";

/** Props for {@link HintCard}. */
interface HintCardProps extends MapCardProps {
  hint: HintSource | undefined;
}

/** A hint in a card beside its mark, titled by who tells it: "Read it"
 * until read, then what it says and "Mark unread", or "Read in the
 * game". */
export function HintCard({ hint, ...card }: HintCardProps) {
  if (!hint) return null;

  return (
    <MapCard
      {...card}
      label={hint.title}
      className="flex w-72 flex-col items-start gap-2"
    >
      <RequestProvider>
        <p className="font-semibold">{hint.title}</p>
        {hint.says && (
          <div>
            <SaidLines says={hint.says} className="text-ap-ink" />
          </div>
        )}
        <ReadButton hint={hint} />
      </RequestProvider>
    </MapCard>
  );
}
