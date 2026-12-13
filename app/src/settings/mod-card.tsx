import { useSortable } from "@dnd-kit/sortable";
import { CSS } from "@dnd-kit/utilities";
import {
  Box,
  CircleAlert,
  Ellipsis,
  File,
  FileCode,
  Footprints,
  GripVertical,
  Image,
  Layers,
  LayoutPanelTop,
  type LucideIcon,
  Package,
  Sparkles,
  Type,
  Volume2,
} from "lucide-react";
import { type ReactNode, useMemo, useState } from "react";
import type { Overlay } from "@/bindings";
import { InlineError } from "@/components/callout";
import { linkClass } from "@/components/styles";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Switch } from "@/components/ui/switch";
import { count } from "@/lib/format";
import { cn } from "@/lib/utils";
import {
  filesOf,
  type Kind,
  kindsOf,
  kindWords,
  type Listed,
  modName,
  type Overlap,
  textLines,
  tilde,
} from "@/settings/mods";
import { useSeeds } from "@/stores/seeds";

const KIND_ICONS: Record<Kind, LucideIcon> = {
  models: Box,
  textures: Image,
  animations: Footprints,
  sounds: Volume2,
  text: Type,
  interface: LayoutPanelTop,
  packs: Package,
  other: File,
};

/** Props for {@link ModCard}. */
export interface ModCardProps {
  mod: Overlay;
  listed: Listed | undefined;
  overlap: Overlap | null;
  toggle: (on: boolean) => void;
  remove: () => void;
  /** Opens the folder in the file browser. */
  reveal: () => void;
  /** Picks the folder again, for one that's gone. */
  locate: () => void;
}

/** One mod as a card in the load order: a handle to drag it by, its name
 * and folder, how many files it has, its switch and menu, a chip for each
 * kind of file it changes, and under a hairline what to know about it. */
export function ModCard({
  mod,
  listed,
  overlap,
  toggle,
  remove,
  reveal,
  locate,
}: ModCardProps) {
  const name = modName(mod.path);
  const [seedNotes] = useSeeds.usePath("modNotes");
  const lines = useMemo(() => textLines(seedNotes, name), [seedNotes, name]);
  const sort = useSortable({ id: mod.path });
  const files = filesOf(listed);
  const kinds = files ? kindsOf(files.files) : [];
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
  return (
    <li
      ref={sort.setNodeRef}
      style={{
        transform: CSS.Transform.toString(sort.transform),
        transition: sort.transition,
      }}
      className={cn(
        "rounded-md border border-line bg-surface shadow-xs",
        sort.isDragging && "relative z-10 shadow-md",
      )}
    >
      <div className="grid grid-cols-[20px_minmax(0,1fr)_auto_auto_auto] items-center gap-2.5 py-2.5 pr-2 pl-2">
        <button
          type="button"
          ref={sort.setActivatorNodeRef}
          {...sort.attributes}
          {...sort.listeners}
          aria-label={`Move ${name}`}
          className="grid cursor-grab touch-none place-items-center rounded text-ink-faint outline-none focus-visible:ring-2 focus-visible:ring-ring active:cursor-grabbing"
        >
          <GripVertical className="size-4" />
        </button>
        <div className="min-w-0">
          <div className="flex items-center gap-2 font-semibold text-sm leading-5">
            <span className={cn("truncate", !mod.on && "opacity-55")}>
              {name}
            </span>
            {!mod.on && <Badge>Off</Badge>}
          </div>
          <div
            className={cn(
              "type-mono truncate text-ink-faint text-xs",
              !mod.on && "opacity-55",
            )}
          >
            {tilde(mod.path)}
          </div>
        </div>
        {files ? (
          <span className="whitespace-nowrap text-ink-faint text-xs tabular-nums">
            {count(files.files.length, "file")}
          </span>
        ) : (
          <span />
        )}
        <Switch
          checked={mod.on}
          onCheckedChange={toggle}
          aria-label={`Use ${name}`}
        />
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <Button variant="ghost" size="icon-sm" aria-label={`${name} menu`}>
              <Ellipsis />
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end">
            <DropdownMenuItem disabled={files === null} onSelect={reveal}>
              Open folder
            </DropdownMenuItem>
            <DropdownMenuItem onSelect={remove}>
              Remove
              <span className="text-ink-faint text-xs">the folder stays</span>
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      </div>
      {kinds.length > 0 && (
        <ul
          aria-label={`What ${name} changes`}
          className={cn(
            "flex flex-wrap gap-1 pr-3 pb-2.5 pl-10.5",
            !mod.on && "opacity-55",
          )}
        >
          {kinds.map((k) => {
            const Icon = KIND_ICONS[k.kind];
            return (
              <li
                key={k.kind}
                className="inline-flex h-5.5 items-center gap-1.25 rounded-sm bg-surface-sunken px-2 text-ink-muted text-xs"
              >
                <Icon aria-hidden className="size-3 text-ink-faint" />
                <b className="font-medium text-ink tabular-nums">{k.count}</b>{" "}
                {kindWords(k)}
              </li>
            );
          })}
        </ul>
      )}
      {listed && "error" in listed && (
        <div className="px-3 pb-2.5 pl-10.5">
          <InlineError error={listed.error} />
        </div>
      )}
      {notes.length > 0 && (
        <ul className="flex flex-col gap-px border-line border-t">{notes}</ul>
      )}
    </li>
  );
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
