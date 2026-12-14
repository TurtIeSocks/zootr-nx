import { GhostButton } from "@/components/buttons/ghost";
import { useShell } from "@/stores/shell";

/** The button that opens and closes the locked settings. Subscribes to
 * whether they show. */
export function LockedView() {
  const [open, setOpen] = useShell.usePath("play.play.locked.open", false);

  return (
    <GhostButton aria-expanded={open} onClick={() => setOpen(!open)}>
      {open ? "Hide" : "View"}
    </GhostButton>
  );
}
