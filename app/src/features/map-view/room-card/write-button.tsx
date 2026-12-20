import {
  GhostButton,
  type GhostButtonProps,
  GhostIconButton,
} from "@/components/buttons/ghost";
import { useWrite } from "@/features/map-view/room-card/use-write";
import { useBusy } from "@/lib/request";

/** Props for {@link WriteButton}. */
interface WriteButtonProps extends Omit<GhostButtonProps, "onClick"> {
  /** The write it runs. */
  write: () => Promise<unknown>;
  /** An icon alone. */
  icon?: boolean;
}

/** A ghost button that runs a write in the card's request, off while one
 * runs. */
export function WriteButton({
  write: req,
  icon = false,
  disabled,
  ...props
}: WriteButtonProps) {
  const busy = useBusy();
  const write = useWrite();

  const Base = icon ? GhostIconButton : GhostButton;

  return (
    <Base {...props} disabled={busy || disabled} onClick={() => write(req)} />
  );
}
