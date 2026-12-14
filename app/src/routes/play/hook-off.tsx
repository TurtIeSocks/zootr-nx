import { HookOffNote } from "@/routes/play/hook-off-note";
import { useSeeds } from "@/stores/seeds";

/** The note for `target` when it's known and its hook is off. Subscribes to
 * the target's entry. */
export function HookOff({ target }: { target: string }) {
  const found = useSeeds((s) =>
    s.status.targets.some((t) => t.name === target),
  );
  const hookOff = useSeeds(
    (s) => s.status.targets.find((t) => t.name === target)?.hook_off,
  );

  if (!hookOff || !found) return null;

  return <HookOffNote name={target} />;
}
