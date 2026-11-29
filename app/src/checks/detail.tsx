import { X } from "lucide-react";
import { useEffect, useState } from "react";
import { commands, type Details, type Row } from "@/bindings";
import { nameOf, statusLabel } from "@/checks/rows";
import { AgeBadge } from "@/checks/status";
import { Button } from "@/components/ui/button";
import { call } from "@/lib/api";
import { Needs } from "@/play/spoiler/needs";
import { itemOf, parts, whereOf } from "@/play/spoiler/rows";
import { useChecks } from "@/stores/checks";
import { useUi } from "@/stores/ui";

const link =
  "cursor-pointer font-medium text-ink underline decoration-line-strong underline-offset-2 hover:decoration-ink";

/** What logic says the picked check lacks, asked again whenever its
 * standing changes. */
function useDetails(row: Row) {
  const [details, setDetails] = useState<Details | null>(null);
  const { hash } = row.spot;
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new status means new details
  useEffect(() => {
    let live = true;
    call(commands.checksDetails(hash)).then(
      (d) => live && setDetails(d),
      () => live && setDetails(null),
    );
    return () => {
      live = false;
    };
  }, [hash, row.status]);
  return details;
}

/** Props for {@link Lacks}. */
interface LacksProps {
  row: Row;
}

/** What Link still needs for an out-of-logic check: what its rule lacks
 * where he stands, or the ways into a place he can't reach. */
function Lacks({ row }: LacksProps) {
  const details = useDetails(row);
  const [start] = useChecks.usePath("start");
  const spots = useChecks((s) => s.rows).map((r) => r.spot);
  if (row.status === "never")
    return (
      <p className="mt-1 text-ink-muted">No item gets Link to it at this age</p>
    );
  if (row.status !== "out_of_logic" || !details) return null;
  if (details.missing)
    return (
      <Needs
        label="Missing"
        parts={parts(
          details.missing,
          details.missing_items,
          spots,
          start,
          false,
        )}
        empty={null}
      />
    );
  if (details.ways_in.length === 0)
    return <p className="mt-1 text-ink-muted">Link can't reach it yet</p>;
  return (
    <div className="mt-1 text-ink-muted">
      <span className="text-ink-faint">Ways in: </span>
      <ul className="inline">
        {details.ways_in.map((w) => (
          <li
            key={`${w.from} ${w.to} ${w.needs}`}
            className="after:content-['·'] after:px-1.5 last:after:content-none"
          >
            {w.from ? `from ${w.from}: ` : "inside: "}
            <span className="font-medium text-ink">{w.needs}</span>
          </li>
        ))}
      </ul>
    </div>
  );
}

/** The picked check at the tab's foot: its rule in item names, what Link
 * still lacks, and with spoilers on what it holds and where each item it
 * needs is. */
export function CheckDetail() {
  const row = useChecks((s) => s.rows.find((r) => r.spot.hash === s.picked));
  const rows = useChecks((s) => s.rows);
  const [start] = useChecks.usePath("start");
  const [spoilers] = useUi.usePath("checks.spoilers");
  if (!row) return null;
  const spots = rows.map((r) => r.spot);
  const { spot } = row;
  const label = statusLabel(row.checked ? "done" : row.status);
  const pick = (hash: string) => useChecks.setPath("picked", hash);
  return (
    <section
      aria-label="Check detail"
      className="max-h-56 shrink-0 overflow-auto border-line border-t bg-surface px-5 py-3 text-[13px]"
    >
      <div className="flex items-center gap-2 font-medium">
        <span>{nameOf(row)}</span>
        <AgeBadge age={row.age} />
        {label && <span className="text-ink-muted text-xs">{label}</span>}
        <Button
          size="icon-sm"
          variant="ghost"
          className="ml-auto"
          aria-label="Close check detail"
          onClick={() => useChecks.setPath("picked", null)}
        >
          <X />
        </Button>
      </div>
      <Needs
        label="Needs"
        parts={parts(
          spot.need ?? "",
          spot.need_items ?? [],
          spots,
          start,
          spoilers,
        )}
        empty="no rule, logic has no location here"
        giver={(p) => (
          <button
            type="button"
            className={link}
            onClick={() => pick(p.giver.hash)}
          >
            {p.name}
            {` (${[
              p.giver.round != null && `round ${p.giver.round}`,
              whereOf(p.giver),
            ]
              .filter(Boolean)
              .join(", ")})`}
          </button>
        )}
      />
      <Lacks row={row} />
      {spoilers && (
        <p className="mt-1 text-ink-muted">
          <span className="text-ink-faint">Holds: </span>
          <span className="font-medium text-ink">{itemOf(spot)}</span>
        </p>
      )}
    </section>
  );
}
