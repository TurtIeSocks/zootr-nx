import { X } from "lucide-react";
import { useEffect, useState } from "react";
import {
  commands,
  type Details,
  type Held,
  type Row,
  type Spot,
  type Term,
} from "@/bindings";
import { bugUrl, openIssue } from "@/checks/report";
import { kindOf, nameOf, needsOf, statusLabel } from "@/checks/rows";
import { AgeBadge, HintLine, RoomBadges } from "@/checks/status";
import { Terms } from "@/checks/terms";
import { Button } from "@/components/ui/button";
import { call } from "@/lib/api";
import { tickedAt } from "@/lib/format";
import { cn } from "@/lib/utils";
import { Needs } from "@/play/spoiler/needs";
import {
  itemOf,
  type Named,
  type Part,
  parts,
  ruleInWords,
  whereOf,
} from "@/play/spoiler/rows";
import { useChecks } from "@/stores/checks";
import { useUi } from "@/stores/ui";

const link =
  "cursor-pointer font-medium text-ink underline decoration-line-strong underline-offset-2 hover:decoration-ink";

/** What logic says the picked check needs and lacks, asked again
 * whenever its standing changes. */
function useDetails(row: Row | undefined) {
  const [details, setDetails] = useState<Details | null>(null);
  const hash = row?.spot.hash;
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new status means new details
  useEffect(() => {
    if (hash == null) return;
    let live = true;
    call(commands.checksDetails(hash)).then(
      (d) => live && setDetails(d),
      () => live && setDetails(null),
    );
    return () => {
      live = false;
    };
  }, [hash, row?.status]);
  return details;
}

/** Props for {@link Lacks}. */
interface LacksProps {
  row: Row;
  details: Details | null;
  spots: Spot[];
  start: Held[];
  /** The map's dev mode: shown whatever the check's status. */
  dev?: boolean;
}

/** What Link still lacks for a check that needs items: what its rule
 * lacks where he stands, or the ways into a place he can't reach. */
function Lacks({ row, details, spots, start, dev }: LacksProps) {
  const needs = kindOf(row.status) === "needs";
  if (!(needs || dev) || !details) return null;
  // Lacking all it needs, Needs already says it.
  if (details.missing.length > 0 && sameTerms(details.missing, details.needs))
    return null;
  if (details.missing.length > 0)
    return (
      <Terms
        label="Missing"
        terms={details.missing}
        spots={spots}
        start={start}
      />
    );
  if (details.ways_in.length === 0 && !needs)
    return (
      <p className="mt-1 text-ink-muted">
        <span className="text-ink-faint">Lacks: </span>nothing
      </p>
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

/** Props for {@link ToFind}. */
interface ToFindProps {
  row: Row;
  spots: Spot[];
  start: Held[];
  /** The map's dev mode: says so when there's nothing to find. */
  dev?: boolean;
}

/** The items a check needs, in words, as many as its status counts. An
 * item needed twice reads once, with its count. */
function ToFind({ row, spots, start, dev }: ToFindProps) {
  const items = needsOf(row.status);
  if (items.length === 0 && dev)
    return (
      <p className="mt-1 text-ink-muted">
        <span className="text-ink-faint">To find: </span>nothing
      </p>
    );
  if (items.length === 0) return null;
  const counts = new Map<string, number>();
  for (const id of items) counts.set(id, (counts.get(id) ?? 0) + 1);
  const name = (id: string) => {
    const [p] = parts(id, [id], spots, start, false);
    return p && "name" in p ? p.name : id;
  };
  return (
    <div className="mt-1 text-ink-muted">
      <span className="text-ink-faint">To find: </span>
      <ul className="inline">
        {[...counts].map(([id, n]) => (
          <li
            key={id}
            className="inline after:px-1.5 after:content-['·'] last:after:content-none"
          >
            <span className="font-medium text-ink">
              {name(id)}
              {n > 1 && ` ×${n}`}
            </span>
          </li>
        ))}
      </ul>
    </div>
  );
}

/** Whether `a` and `b` name the same terms, in the same order. */
const sameTerms = (a: Term[], b: Term[]) =>
  a.length === b.length && a.every((t, i) => t.text === b[i]?.text);

/** Each item a term names, once, as a link to where it is. */
function where(terms: Term[], spots: Spot[], start: Held[]): Part[] {
  const ids = [...new Set(terms.flatMap((t) => t.items))];
  return ids
    .flatMap((id) => parts(id, [id], spots, start, true))
    .filter((p) => !("text" in p) && p.giver)
    .flatMap((p, i) => (i === 0 ? [p] : [{ text: " · " }, p]));
}

/** Props for {@link ReportBug}. */
interface ReportBugProps {
  row: Row;
  details: Details | null;
}

/** Opens a new issue about the check in the browser, filled in from the
 * detail. */
function ReportBug({ row, details }: ReportBugProps) {
  const report = () => openIssue((v) => bugUrl(row, details, v));
  return (
    <p className="mt-2 text-xs">
      <button
        type="button"
        className={cn(link, "font-normal text-ink-muted")}
        onClick={() => void report()}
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
      <CheckInfo row={row} onClose={() => useChecks.setPath("picked", null)} />
    </section>
  );
}

/** Props for {@link CheckInfo}. */
interface CheckInfoProps {
  row: Row;
  /** Given, a close button in its heading calls it. */
  onClose?: () => void;
  /** The map's dev mode: what it holds and where, and what it lacks and
   * has to find, whatever the spoilers setting and the check's status. */
  dev?: boolean;
}

/** A check: its rule in words, what Link still lacks, and with spoilers on
 * what it holds and where each item it lacks is. A link to another check
 * picks that one. */
export function CheckInfo({ row, onClose, dev }: CheckInfoProps) {
  const rows = useChecks((s) => s.rows);
  const [start] = useChecks.usePath("start");
  const [setting] = useUi.usePath("checks.spoilers");
  const spoilers = setting || !!dev;
  const details = useDetails(row);
  const spots = rows.map((r) => r.spot);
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
  const found =
    spoilers && (dev || kindOf(row.status) === "needs") && details
      ? where(details.missing, spots, start)
      : [];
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
          {details && details.needs.length > 0 ? (
            <Terms
              label="Needs"
              terms={details.needs}
              spots={spots}
              start={start}
            />
          ) : (
            <Needs
              label="Needs"
              parts={ruleInWords(spot, spots, start, spoilers)}
              empty="no rule, logic has no location here"
              giver={giver}
            />
          )}
          <ToFind row={row} spots={spots} start={start} dev={dev} />
          <Lacks
            row={row}
            details={details}
            spots={spots}
            start={start}
            dev={dev}
          />
          {found.length > 0 && (
            <Needs label="Where" parts={found} empty={null} giver={giver} />
          )}
          {spoilers && (
            <p className="mt-1 text-ink-muted">
              <span className="text-ink-faint">Holds: </span>
              <span className="font-medium text-ink">{itemOf(spot)}</span>
            </p>
          )}
        </>
      )}
      <ReportBug row={row} details={details} />
    </>
  );
}
