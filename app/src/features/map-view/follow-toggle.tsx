import { Radio } from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { GLASS } from "@/features/map-view/glass";
import { cn } from "@/lib/utils";

/** Props for {@link FollowToggle}. */
interface FollowToggleProps {
  follows: boolean;
  onToggle: () => void;
}

/** Says whether what's under it follows the running game: pressed while it
 * does. */
export function FollowToggle({ follows, onToggle }: FollowToggleProps) {
  const label = follows ? "Following the game" : "Follow the game";

  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <Button
          type="button"
          size="icon-sm"
          variant={follows ? "selected" : "secondary"}
          aria-pressed={follows}
          aria-label="Follow the game"
          className={cn(GLASS, "rounded-sm")}
          onClick={onToggle}
        >
          <Radio />
        </Button>
      </TooltipTrigger>
      <TooltipContent side="right">{label}</TooltipContent>
    </Tooltip>
  );
}
