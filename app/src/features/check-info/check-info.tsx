import { X } from "lucide-react";
import { type ReactNode, useMemo } from "react";
import type { Details, Row, Spot } from "@/bindings";
import { Blurred } from "@/components/blurred";
import { Needs } from "@/components/needs";
import { Button } from "@/components/ui/button";
import { AgeBadge } from "@/features/check-info/age-badge";
import { AgesLine } from "@/features/check-info/ages-line";
import { HintLine } from "@/features/check-info/hint-line";
import { HoldsLine } from "@/features/check-info/holds-line";
import { NeedsLine } from "@/features/check-info/needs-line";
import { RoomBadges } from "@/features/check-info/room-badges";
import { useDetails } from "@/features/check-info/use-details";
import { where } from "@/features/check-info/where";
import { checkNote } from "@/lib/checks/report";
import { itemSeen, kindOf, nameOf, standingLabel } from "@/lib/checks/rows";
import { tickedAt } from "@/lib/format";
import { itemOf, type Named, ruleInWords, whereOf } from "@/lib/spoiler/rows";
import { cn } from "@/lib/utils";
import { useChecks } from "@/stores/checks";
import { fileIssue } from "@/stores/report";

const link =
  "cursor-pointer font-medium text-ink underline decoration-line-strong underline-offset-2 hover:decoration-ink";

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
  const label = standingLabel(row);

  return (
    <>
      <div className="flex items-center gap-2 font-medium">
        <span>{nameOf(row)}</span>
        <AgeBadge age={row.age} first={row.first} />
        <RoomBadges row={row} />
        {row.unshuffled && (
          <span className="text-ink-muted text-xs">Not shuffled</span>
        )}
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
      <HoldsLine row={row} className="mt-1" />
      <Standing row={row} dev={dev} showWhere={showWhere} />
    </>
  );
}

/** Props for {@link Standing}. */
interface StandingProps {
  row: Row;
  dev?: boolean;
  showWhere: boolean;
}

/** What the check gives or lacks, under the bug report link. Asks logic
 * for the check's details, which both of them tell. */
function Standing({ row, dev, showWhere }: StandingProps) {
  const details = useDetails(row);

  return (
    <ReportBug row={row} details={details}>
      {row.checked ? (
        <>
          <p className="mt-1 text-ink-muted">
            <span className="text-ink-faint">Received: </span>
            <span className="font-medium text-ink">{itemOf(row.spot)}</span>
          </p>
          {row.ticked != null && (
            <p className="mt-1 text-ink-muted">
              <span className="text-ink-faint">Ticked </span>
              {tickedAt(row.ticked)}
            </p>
          )}
        </>
      ) : (
        <Lacks row={row} details={details} dev={dev} showWhere={showWhere} />
      )}
    </ReportBug>
  );
}

/** Props for {@link Lacks}. */
interface LacksProps {
  row: Row;
  details: Details | null;
  dev?: boolean;
  showWhere: boolean;
}

/** An unchecked check's needs, what it holds, and where the items it
 * lacks are. */
function Lacks({ row, details, dev, showWhere }: LacksProps) {
  const { spot } = row;
  // Link saw it lying there, so there's nothing to spoil.
  const seen = dev ? null : itemSeen(row);
  const told = dev || !!seen || row.unshuffled;

  return (
    <>
      {details && details.ages.length > 0 ? (
        <>
          <NeedsLine details={details} />
          <AgesLine details={details} />
        </>
      ) : (
        <Rule row={row} dev={dev} />
      )}
      <p className="mt-1 text-ink-muted">
        <span className="text-ink-faint">Holds: </span>
        <Spoil dev={told} hash={spot.hash} label="Show what it holds">
          <span className="font-medium text-ink">{seen ?? itemOf(spot)}</span>
        </Spoil>
      </p>
      {showWhere && <Where row={row} details={details} dev={dev} />}
    </>
  );
}

/** Props for {@link Rule}. */
interface RuleProps {
  row: Row;
  dev?: boolean;
}

/** The check's rule in words, from the rows and what Link holds at the
 * start. Subscribes to both. */
function Rule({ row, dev }: RuleProps) {
  const rows = useChecks((s) => s.rows);
  const start = useChecks((s) => s.start);

  const spots = useMemo(() => rows.map((r) => r.spot), [rows]);

  return (
    <Needs
      label="Needs"
      parts={ruleInWords(row.spot, spots, start, !!dev)}
      empty="no rule, logic has no location here"
      giver={(part) => <Giver part={part} />}
    />
  );
}

/** Props for {@link Where}. */
interface WhereProps {
  row: Row;
  details: Details | null;
  dev?: boolean;
}

/** Where each item the check lacks is, blurred until clicked. Subscribes
 * to the rows and what Link holds at the start. */
function Where({ row, details, dev }: WhereProps) {
  const rows = useChecks((s) => s.rows);
  const start = useChecks((s) => s.start);

  const lacking = details?.steps.filter((s) => !s.met).flatMap((s) => s.items);

  const spots = useMemo(() => rows.map((r) => r.spot), [rows]);

  const found =
    (dev || kindOf(row.status) === "needs") && lacking
      ? where(lacking, spots, start)
      : [];

  if (found.length === 0) return null;

  return (
    <Spoil dev={dev} hash={row.spot.hash} label="Show where the items are">
      <Needs
        label="Where"
        parts={found}
        empty={null}
        giver={(part) => <Giver part={part} />}
      />
    </Spoil>
  );
}

/** Props for {@link Spoil}. */
interface SpoilProps {
  dev?: boolean;
  /** The check it is on: another check blurs it again. */
  hash: string;
  label: string;
  children: ReactNode;
}

/** `children` as they are when `dev`, otherwise blurred until clicked. */
function Spoil({ dev, hash, label, children }: SpoilProps) {
  if (dev) return children;

  return (
    <Blurred key={`${hash} ${label}`} label={label}>
      {children}
    </Blurred>
  );
}

/** An item's name as a button that picks the check that gives it. */
function Giver({ part }: { part: Named & { giver: Spot } }) {
  const { giver, name } = part;

  return (
    <button
      type="button"
      className={link}
      onClick={() => useChecks.setPath("picked", giver.hash)}
    >
      {name}
      {` (${[giver.round != null && `round ${giver.round}`, whereOf(giver)]
        .filter(Boolean)
        .join(", ")})`}
    </button>
  );
}

/** Props for {@link ReportBug}. */
interface ReportBugProps {
  row: Row;
  details: Details | null;
  children: ReactNode;
}

/** `children`, then a link that opens the check's issue form with its
 * details in their own field. */
function ReportBug({ row, details, children }: ReportBugProps) {
  const report = () =>
    void fileIssue({ note: "", known: checkNote(row, details), kind: "check" });

  return (
    <>
      {children}
      <p className="mt-2 text-xs">
        <button
          type="button"
          className={cn(link, "font-normal text-ink-muted")}
          onClick={report}
        >
          Report a bug
        </button>
      </p>
    </>
  );
}
