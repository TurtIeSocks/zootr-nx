import type { ReactNode } from "react";
import type { Archipelago } from "@/bindings";
import { Help } from "@/components/help";
import { noteClass } from "@/components/styles";
import { Tip } from "@/components/tip";
import { Badge, ChangedDot } from "@/components/ui/badge";
import { Label } from "@/components/ui/label";
import type { HelpTopic } from "@/lib/help-topics";
import { type ApMark, apMark, untested } from "@/lib/setting";
import { cn } from "@/lib/utils";

/** Marks a setting not yet played through. */
export function UntestedBadge() {
  return (
    <Tip focusable tip="Not played through yet, so it may misbehave">
      <Badge variant="gold">Untested</Badge>
    </Tip>
  );
}

/** Marks an unfinished setting, shown only with developer tools on. */
export function ExperimentalBadge() {
  return (
    <Tip
      focusable
      tip="Unfinished and shown only with developer tools on: a seed may soft-lock"
    >
      <Badge variant="gold">Experimental</Badge>
    </Tip>
  );
}

/** Props for {@link ApBadge}. */
export interface ApBadgeProps {
  /** How the Archipelago world leaves it out, or nothing while it offers
   * it. */
  mark: ApMark | undefined;
}

/** Marks a setting or pick the Archipelago world leaves out or forces on,
 * saying why. */
export function ApBadge({ mark }: ApBadgeProps) {
  if (!mark) return null;

  return (
    <Tip focusable tip={mark.why}>
      <Badge variant="ap">{mark.label}</Badge>
    </Tip>
  );
}

/** Props for {@link Row}. */
export interface RowProps {
  /** The control's id. The label is `${id}-label`. */
  id: string;
  label: string;
  /** A help bubble beside the label. */
  help?: HelpTopic;
  /** Its "Untested." prefix becomes a badge. */
  description: string;
  /** Marks it Experimental. */
  experimental?: boolean;
  /** Marks the row with the gold dot. */
  changed?: boolean;
  /** Mutes the label. */
  locked?: boolean;
  /** Marks a setting the Archipelago world leaves out. */
  archipelago?: Archipelago;
  /** A line under the description. */
  under?: ReactNode;
  children: ReactNode;
}

/** A row's frame: label with any badge, the full description, and the
 * control at the trailing edge. */
export function Row({
  id,
  label,
  help,
  description,
  experimental,
  changed,
  locked,
  archipelago,
  under,
  children,
}: RowProps) {
  const [isUntested, text] = untested(description);

  return (
    <div
      data-reveal
      className="group/row relative grid min-h-15 grid-cols-[minmax(0,1fr)_auto] items-center gap-6 rounded-md p-3 transition-colors duration-(--duration-fast) ease-out hover:bg-surface-hover"
    >
      <div className="min-w-0">
        <div className="flex items-center gap-2">
          {changed && (
            <span role="img" aria-label="changed" className="-ml-3.5 flex">
              <ChangedDot />
            </span>
          )}
          <Label
            id={`${id}-label`}
            htmlFor={id}
            className={cn(
              "text-sm leading-5",
              locked ? "text-ink-muted" : "cursor-pointer",
            )}
          >
            {label}
          </Label>
          {help && <Help topic={help} />}
          {isUntested && <UntestedBadge />}
          {experimental && <ExperimentalBadge />}
          {archipelago && <ApBadge mark={apMark(archipelago)} />}
        </div>
        {text && (
          <p className={cn(noteClass, "mt-0.5 max-w-[62ch] text-pretty")}>
            {text}
          </p>
        )}
        {under}
      </div>
      <div className="flex items-center gap-2">{children}</div>
    </div>
  );
}
