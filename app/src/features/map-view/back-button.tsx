import { ArrowLeft } from "lucide-react";
import type { ComponentProps } from "react";
import type { MapState } from "@/bindings";
import { Button } from "@/components/ui/button";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { useBackName } from "@/features/map-view/use-history";
import type { MapPlace } from "@/stores/moments-pages";

/** Where a map is, which its history is kept under. */
interface Where {
  place: MapPlace;
  state: MapState;
}

/** Props for {@link BackButton}. */
interface BackButtonProps extends Where {
  /** Goes back a pane, none with nowhere to go. */
  back: (() => void) | undefined;
}

/** Back a pane, named for where it goes, in its label and its tip. */
export function BackButton({ place, state, back }: BackButtonProps) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <BackArrow
          place={place}
          state={state}
          disabled={!back}
          onClick={back}
        />
      </TooltipTrigger>
      <TooltipContent side="right">
        <BackText place={place} state={state} />
      </TooltipContent>
    </Tooltip>
  );
}

/** The button, labelled for where it goes. It subscribes to the map's
 * history. */
function BackArrow({
  place,
  state,
  ...props
}: Where & ComponentProps<typeof Button>) {
  const name = useBackName(place, state);

  return (
    <Button
      {...props}
      size="icon-sm"
      variant="secondary"
      className="shadow-md"
      aria-label={`Back to ${name}`}
    >
      <ArrowLeft />
    </Button>
  );
}

/** The tip's words: where back goes. It subscribes to the map's history. */
function BackText({ place, state }: Where) {
  const name = useBackName(place, state);

  return `Back to ${name}`;
}
