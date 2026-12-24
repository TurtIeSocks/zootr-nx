import {
  GhostButton,
  type GhostButtonProps,
  GhostIconButton,
} from "@/components/buttons/ghost";
import { useBusy } from "@/lib/request";

/** Props for {@link IdleButton}. */
export interface IdleButtonProps extends GhostButtonProps {
  /** An icon alone. */
  icon?: boolean;
}

/** A ghost button that's off while one of the card's writes runs. */
export function IdleButton({
  icon = false,
  disabled,
  ...props
}: IdleButtonProps) {
  const busy = useBusy();

  const Base = icon ? GhostIconButton : GhostButton;

  return <Base {...props} disabled={busy || disabled} />;
}
