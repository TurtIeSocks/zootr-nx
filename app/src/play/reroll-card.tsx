import type { RunRow } from "@/bindings";
import { ArmedButton } from "@/components/armed-button";
import { CLOSE_GAME } from "@/lib/config";
import { rerollRun } from "@/stores/run-play";
import { useSeeds, useTargetRunning } from "@/stores/seeds";

/** The foot of a started standard run's Play page: a new seed from the
 * same settings, which wipes the run's save and tracker. It asks twice. */
export function RerollCard({ row }: { row: RunRow }) {
  const [busy] = useSeeds.usePath("busy");
  const running = useTargetRunning(row.run.target);
  return (
    <section className="flex flex-wrap items-center gap-4 rounded-lg border border-line bg-surface p-4 shadow-xs">
      <div className="min-w-0 flex-1">
        <h2 className="font-semibold text-[15px] leading-[22px]">Reroll</h2>
        <p className="mt-0.5 text-[13px] text-ink-muted">
          Same settings, new seed. This run's save and tracker are wiped.
          {running && ` ${CLOSE_GAME}.`}
        </p>
      </div>
      <ArmedButton
        verb="reroll"
        variant="danger-ghost"
        disabled={busy || running}
        onAct={() => void rerollRun(row.run.id)}
      >
        Reroll
      </ArmedButton>
    </section>
  );
}
