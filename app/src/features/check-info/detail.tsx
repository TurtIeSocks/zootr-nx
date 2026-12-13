import { X } from "lucide-react";
import { type ReactNode, useEffect, useMemo, useState } from "react";
import {
  commands,
  type Details,
  type Held,
  type Row,
  type Spot,
} from "@/bindings";
import { Blurred } from "@/components/blurred";
import { Needs } from "@/components/needs";
import { Button } from "@/components/ui/button";
import { AgesLine, NeedsLine } from "@/features/check-info/needs";
import { AgeBadge, HintLine, RoomBadges } from "@/features/check-info/status";
import { call } from "@/lib/api";
import { checkNote } from "@/lib/checks/report";
import { kindOf, nameOf, statusLabel } from "@/lib/checks/rows";
import { tickedAt } from "@/lib/format";
import {
  itemOf,
  type Named,
  type Part,
  parts,
  ruleInWords,
  whereOf,
} from "@/lib/spoiler/rows";
import { cn } from "@/lib/utils";
import { useChecks } from "@/stores/checks";
import { fileIssue } from "@/stores/report";

const link =
  "cursor-pointer font-medium text-ink underline decoration-line-strong underline-offset-2 hover:decoration-ink";

/** What logic says the picked check needs and lacks, asked again
 * whenever its standing changes. */
function useDetails(row: Row | undefined) {
  const [details, setDetails] = useState<Details | null>(null);
  const hash = row?.spot.hash;
  const id = useChecks((s) => s.id);
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new status means new details
  useEffect(() => {
    if (hash == null || id === null) return;
    let live = true;
    call(commands.checksDetails(id, hash)).then(
      (d) => live && setDetails(d),
      () => live && setDetails(null),
    );
    return () => {
      live = false;
    };
  }, [hash, id, row?.status]);
  return details;
}

/** Each item `ids` names, once, as a link to where it is. */
function where(ids: string[], spots: Spot[], start: Held[]): Part[] {
  return [...new Set(ids)]
    .flatMap((id) => parts(id, [id], spots, start, true))
    .filter((p) => !("text" in p) && p.giver)
    .flatMap((p, i) => (i === 0 ? [p] : [{ text: " · " }, p]));
}

/** Props for {@link ReportBug}. */
interface ReportBugProps {
  row: Row;
  details: Details | null;
}

/** Opens the check's issue form with its details in their own field. */
function ReportBug({ row, details }: ReportBugProps) {
  const report = () =>
    void fileIssue({ note: "", known: checkNote(row, details), kind: "check" });
  return (
    <p className="mt-2 text-xs">
      <button
        type="button"
        className={cn(link, "font-normal text-ink-muted")}
        onClick={report}
      >
        Report a bug
      </button>
    </p>
  );
}

/** The picked check at the tab's foot, as {@link CheckInfo} tells it. */
export function CheckDetail() {
  const row = useChecks((s) => s.rows.find((r) => r.spot.hash === s.picked));
  if (!row) return null;
  return (
    <section
      aria-label="Check detail"
      className="max-h-56 shrink-0 overflow-auto border-line border-t bg-surface px-5 py-3 text-[13px]"
    >
      <CheckInfo
        showWhere
        row={row}
        onClose={() => useChecks.setPath("picked", null)}
      />
    </section>
  );
}

/** Props for {@link CheckInfo}. */
interface CheckInfoProps {
  row: Row;
  /** Given, a close button in its heading calls it. */
  onClose?: () => void;
  /** The map's dev mode: what it holds and where each item it lacks is,
   * shown outright, whatever the check's status. */
  dev?: boolean;
  showWhere?: boolean;
}

/** A check: its rule in words, what Link still lacks, and blurred until
 * clicked, what it holds and where each item it lacks is. A link to
 * another check picks that one. */
export function CheckInfo({
  row,
  onClose,
  dev,
  showWhere = false,
}: CheckInfoProps) {
  const rows = useChecks((s) => s.rows);
  const start = useChecks((s) => s.start);
  const details = useDetails(row);
  const spots = useMemo(() => rows.map((r) => r.spot), [rows]);
  const { spot } = row;
  const label = statusLabel(row.checked ? "done" : row.status);
  const pick = (hash: string) => useChecks.setPath("picked", hash);
  const giver = (p: Named & { giver: Spot }) => (
    <button type="button" className={link} onClick={() => pick(p.giver.hash)}>
      {p.name}
      {` (${[
        p.giver.round != null && `round ${p.giver.round}`,
        whereOf(p.giver),
      ]
        .filter(Boolean)
        .join(", ")})`}
    </button>
  );
  const lacking = details?.steps.filter((s) => !s.met).flatMap((s) => s.items);
  const found =
    (dev || kindOf(row.status) === "needs") && lacking
      ? where(lacking, spots, start)
      : [];
  const spoil = (label: string, shown: ReactNode) =>
    dev ? (
      shown
    ) : (
      <Blurred key={`${spot.hash} ${label}`} label={label}>
        {shown}
      </Blurred>
    );
  return (
    <>
      <div className="flex items-center gap-2 font-medium">
        <span>{nameOf(row)}</span>
        <AgeBadge age={row.age} first={row.first} />
        <RoomBadges row={row} />
        {label && <span className="text-ink-muted text-xs">{label}</span>}
        {onClose && (
          <Button
            size="icon-sm"
            variant="ghost"
            // Within the heading's line, so a card with it is the same
            // height as one without.
            className="-my-1.5 -mr-1 ml-auto size-6"
            aria-label="Close check detail"
            onClick={onClose}
          >
            <X />
          </Button>
        )}
      </div>
      <HintLine row={row} className="mt-1" />
      {row.checked ? (
        <>
          <p className="mt-1 text-ink-muted">
            <span className="text-ink-faint">Received: </span>
            <span className="font-medium text-ink">{itemOf(spot)}</span>
          </p>
          {row.ticked != null && (
            <p className="mt-1 text-ink-muted">
              <span className="text-ink-faint">Ticked </span>
              {tickedAt(row.ticked)}
            </p>
          )}
        </>
      ) : (
        <>
          {details && details.ages.length > 0 ? (
            <>
              <NeedsLine details={details} />
              <AgesLine details={details} />
            </>
          ) : (
            <Needs
              label="Needs"
              parts={ruleInWords(spot, spots, start, !!dev)}
              empty="no rule, logic has no location here"
              giver={giver}
            />
          )}
          <p className="mt-1 text-ink-muted">
            <span className="text-ink-faint">Holds: </span>
            {spoil(
              "Show what it holds",
              <span className="font-medium text-ink">{itemOf(spot)}</span>,
            )}
          </p>
          {showWhere &&
            found.length > 0 &&
            spoil(
              "Show where the items are",
              <Needs label="Where" parts={found} empty={null} giver={giver} />,
            )}
        </>
      )}
      <ReportBug row={row} details={details} />
    </>
  );
}
