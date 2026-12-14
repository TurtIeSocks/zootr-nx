import {
  CircleAlert,
  FileCode,
  Layers,
  type LucideIcon,
  Sparkles,
} from "lucide-react";
import { type ReactNode, useMemo, useState } from "react";
import { linkClass } from "@/components/styles";
import { count } from "@/lib/format";
import { filesOf, type Listed, type Overlap, textLines } from "@/lib/mods";
import { cn } from "@/lib/utils";
import { useSeeds } from "@/stores/seeds";

/** Props for {@link ModNotes}. */
interface ModNotesProps {
  /** The mod's folder name. */
  name: string;
  listed: Listed | undefined;
  overlap: Overlap | null;
  /** Picks the folder again, for one that's gone. */
  locate: () => void;
}

/** What to know about a mod under a hairline: a line for a folder that's
 * gone, files others win, the seed's notes, and code it ships. Nothing
 * when there's none. Subscribes to the seeds' notes. */
export function ModNotes({ name, listed, overlap, locate }: ModNotesProps) {
  const seedNotes = useSeeds((s) => s.modNotes);

  const files = filesOf(listed);

  const lines = useMemo(() => textLines(seedNotes, name), [seedNotes, name]);

  const notes = [
    files === null && (
      <Note
        key="gone"
        icon={CircleAlert}
        tone="danger"
        action="Locate…"
        on={locate}
      >
        Folder not found: seeds skip it
      </Note>
    ),
    overlap && (
      <Note
        key="overlap"
        icon={Layers}
        tone="gold"
        action="files"
        pieces={overlap.files}
      >
        {count(overlap.count, "file")} also in {overlap.winner}, which wins them
      </Note>
    ),
    ...lines.map((l) => (
      <Note
        key={l.line}
        icon={Sparkles}
        tone="gold"
        action="lines"
        pieces={l.pieces}
      >
        {l.line}
      </Note>
    )),
    files?.code && (
      <Note key="code" icon={FileCode} tone="info">
        Ships code patches (<code className="type-mono">exefs</code>), which
        aren't applied: only its files are
      </Note>
    ),
  ].filter(Boolean);

  if (notes.length === 0) return null;

  return <ul className="flex flex-col gap-px border-line border-t">{notes}</ul>;
}

/** Props for {@link Note}. */
interface NoteProps {
  icon: LucideIcon;
  tone: "gold" | "info" | "danger";
  /** A link at the trailing edge: `Locate…` runs `on`, `files` and
   * `lines` list `pieces` under the note. */
  action?: "Locate…" | "files" | "lines";
  on?: () => void;
  pieces?: string[];
  children: ReactNode;
}

const TONES = {
  gold: "text-gold-ink",
  info: "text-info-ink",
  danger: "text-danger-ink",
};

/** One line under a mod's hairline: an icon, the words, and an action. */
function Note({ icon: Icon, tone, action, on, pieces, children }: NoteProps) {
  // biome-ignore lint/plugin: the action writes it and the list of pieces below reads it, siblings under this one
  const [shown, setShown] = useState(false);

  const toggles = pieces !== undefined;

  return (
    <li className="flex flex-col">
      <div className="flex items-center gap-2 py-2 pr-3 pl-10.5 text-ink-muted text-[12.5px]">
        <Icon aria-hidden className={cn("size-3.5 shrink-0", TONES[tone])} />
        <span className="min-w-0 flex-1">{children}</span>
        {action && (
          <button
            type="button"
            className={cn(linkClass, "text-[12.5px]")}
            onClick={toggles ? () => setShown(!shown) : on}
          >
            {toggles ? `${shown ? "Hide" : "Show"} ${action}` : action}
          </button>
        )}
      </div>
      {toggles && shown && (
        <ul className="max-h-48 overflow-auto pr-3 pb-2 pl-10.5 font-mono text-[12px] text-ink-muted">
          {pieces.map((piece) => (
            <li key={piece}>{piece}</li>
          ))}
        </ul>
      )}
    </li>
  );
}
