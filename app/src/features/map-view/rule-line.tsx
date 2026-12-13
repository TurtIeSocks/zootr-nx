import { FilePen, FileSymlink } from "lucide-react";
import type { ReactNode } from "react";
import { type At, commands, type RuleLine } from "@/bindings";
import { Button } from "@/components/ui/button";
import { call } from "@/lib/api";
import type { RequestController } from "@/lib/request";
import { cn } from "@/lib/utils";

/** Props for {@link OpenAt}. */
interface OpenAtProps {
  at: At;
  /** The solver's source, by its path under the checkout, not a data
   * file. */
  code?: boolean;
  /** Offers to open it: the logic is the checkout's on disk. */
  disk: boolean;
  /** Runs the open, saying on the card why one failed. */
  acting: RequestController;
}

/** Where a line is written, `path:line`, and a button that opens it there
 * with the editor command. */
export function OpenAt({ at, code = false, disk, acting }: OpenAtProps) {
  const where = `${at.path}:${at.line}`;
  return (
    <span className="inline-flex max-w-full items-center gap-1 align-middle">
      <span className="truncate font-mono text-[11px] text-ink-faint">
        {where}
      </span>
      {disk && (
        <Button
          size="icon-sm"
          variant="ghost"
          className="size-5 shrink-0"
          aria-label={`Open ${where}`}
          disabled={acting.busy}
          onClick={() =>
            acting.run(() => call(commands.devOpen(at.path, at.line, code)))
          }
        >
          <FileSymlink className="size-3.5" />
        </Button>
      )}
    </span>
  );
}

/** Props for {@link OverrideButton}. */
interface OverrideButtonProps {
  /** What it overrides, for its label. */
  what: string;
  acting: RequestController;
  /** Writes the entry of yours and opens it. */
  write: () => Promise<unknown>;
}

/** Writes an entry of yours over a derived one, its needs filled in, and
 * opens it in the editor. */
export function OverrideButton({ what, acting, write }: OverrideButtonProps) {
  return (
    <Button
      size="sm"
      variant="secondary"
      className="mt-1 h-6 px-2 text-xs"
      aria-label={`Override ${what}`}
      disabled={acting.busy}
      onClick={() => acting.run(write)}
    >
      <FilePen className="size-3.5" />
      Override
    </Button>
  );
}

/** Props for {@link RuleLineView}. */
interface RuleLineViewProps {
  line: RuleLine;
  disk: boolean;
  acting: RequestController;
  /** Struck through: the derived entry one of yours replaced. */
  struck?: boolean;
  /** Under the line, like its override. */
  children?: ReactNode;
}

/** One rule: what it is, its needs, why and evidence, and where it's
 * written. */
export function RuleLineView({
  line,
  disk,
  acting,
  struck,
  children,
}: RuleLineViewProps) {
  const tags = [line.yours ? "yours" : "derived", line.guess && "guess"];
  return (
    <li
      className={cn("mt-1", struck && "text-ink-faint line-through")}
      data-struck={struck || undefined}
    >
      <div className="flex flex-wrap items-baseline gap-x-1.5">
        <span className="text-ink-faint">{line.what}</span>
        <span className="font-medium font-mono text-[12px] text-ink">
          {line.needs}
        </span>
        <span className="text-[11px] text-ink-faint">
          {tags.filter(Boolean).join(" · ")}
        </span>
      </div>
      {line.why && <p className="text-ink-muted text-xs">{line.why}</p>}
      {line.evidence.length > 0 && (
        <ul className="list-disc pl-4 text-[11px] text-ink-muted">
          {line.evidence.map((e) => (
            <li key={e}>{e}</li>
          ))}
        </ul>
      )}
      <OpenAt at={line.at} disk={disk} acting={acting} />
      {children}
    </li>
  );
}
