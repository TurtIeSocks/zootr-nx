import { useSortable } from "@dnd-kit/sortable";
import { CSS } from "@dnd-kit/utilities";
import {
  Box,
  Ellipsis,
  File,
  Footprints,
  GripVertical,
  Image,
  LayoutPanelTop,
  type LucideIcon,
  Package,
  Type,
  Volume2,
} from "lucide-react";
import type { Overlay } from "@/bindings";
import { InlineError } from "@/components/callout";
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
import {
  filesOf,
  type Kind,
  kindsOf,
  kindWords,
  type Listed,
  modName,
  type Overlap,
  tilde,
} from "@/lib/mods";
import { cn } from "@/lib/utils";
import { ModNotes } from "./mod-notes";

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
  const sort = useSortable({ id: mod.path });

  const name = modName(mod.path);
  const files = filesOf(listed);
  const kinds = files ? kindsOf(files.files) : [];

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
      <ModNotes name={name} listed={listed} overlap={overlap} locate={locate} />
    </li>
  );
}
