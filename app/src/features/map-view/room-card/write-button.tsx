import {
  IdleButton,
  type IdleButtonProps,
} from "@/features/map-view/room-card/idle-button";
import { useWrite } from "@/features/map-view/room-card/use-write";

/** Props for {@link WriteButton}. */
interface WriteButtonProps extends Omit<IdleButtonProps, "onClick"> {
  /** The write it runs. */
  write: () => Promise<unknown>;
}

/** A ghost button that runs a write in the card's request, off while one
 * runs. */
export function WriteButton({ write: req, ...props }: WriteButtonProps) {
  const write = useWrite();

  return <IdleButton {...props} onClick={() => write(req)} />;
}
