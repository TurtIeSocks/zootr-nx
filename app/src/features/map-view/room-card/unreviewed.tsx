import { commands, type DevEntry } from "@/bindings";
import { Tip } from "@/components/tip";
import { useWrite } from "@/features/map-view/room-card/use-write";
import { call } from "@/lib/api";
import { useBusy } from "@/lib/request";

/** A mark that what it's beside isn't reviewed yet, which marks each of
 * `entries` reviewed when given. */
export function Unreviewed({ entries }: { entries?: DevEntry[] }) {
  const busy = useBusy();
  const write = useWrite();

  const mark = (
    <span className="rounded bg-gold-soft px-1 text-[10px] text-gold-ink">
      unreviewed
    </span>
  );

  if (!entries) return mark;

  return (
    <Tip tip="Mark reviewed">
      <button
        type="button"
        aria-label="Mark reviewed"
        disabled={busy}
        className="hover:opacity-80"
        onClick={() =>
          write(async () => {
            for (const entry of entries) await call(commands.devReview(entry));
          })
        }
      >
        {mark}
      </button>
    </Tip>
  );
}
