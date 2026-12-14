import { CLOSE_GAME } from "@/lib/config";
import { useTargetRunning } from "@/stores/seeds";

/** Says to close the game while `target`'s runs. Subscribes to that. */
export function CloseGameNote({ target }: { target: string }) {
  const running = useTargetRunning(target);

  if (!running) return null;

  return <p className="text-[13px] text-ink-muted">{CLOSE_GAME}.</p>;
}
