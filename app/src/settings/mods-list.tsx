import {
  closestCenter,
  DndContext,
  type DragEndEvent,
  KeyboardSensor,
  PointerSensor,
  useSensor,
  useSensors,
} from "@dnd-kit/core";
import {
  arrayMove,
  SortableContext,
  sortableKeyboardCoordinates,
  useSortable,
  verticalListSortingStrategy,
} from "@dnd-kit/sortable";
import { CSS } from "@dnd-kit/utilities";
import { open } from "@tauri-apps/plugin-dialog";
import {
  CircleAlert,
  Code,
  FolderX,
  GripVertical,
  Plus,
  X,
} from "lucide-react";
import { useEffect, useState } from "react";
import { commands, type Listing, type Overlay } from "@/bindings";
import { Callout, InlineError } from "@/components/callout";
import { Field } from "@/components/field";
import { TipButton } from "@/components/tip-button";
import { Button } from "@/components/ui/button";
import { Switch } from "@/components/ui/switch";
import { count } from "@/lib/format";
import { useRequestState } from "@/lib/request";
import { cn } from "@/lib/utils";
import { APP_FIELDS } from "@/settings/app-fields";
import { modName, type Overlap, overlaps } from "@/settings/mods";
import { saveConfig, useConfig } from "@/stores/config";

/** What a mod's folder held when last listed: its files, `null` once
 * it's gone, or why it couldn't be read. */
type Listed = Listing | null | { error: string };

/** Each of `paths` listed, again whenever the list changes. */
function useListings(paths: string[]): Record<string, Listed | undefined> {
  const [listed, setListed] = useState<Record<string, Listed>>({});
  const key = paths.join("\n");
  useEffect(() => {
    let live = true;
    for (const path of key.split("\n").filter(Boolean)) {
      commands.modFiles(path).then((r) => {
        const now = r.status === "ok" ? r.data : { error: r.error };
        if (live) setListed((l) => ({ ...l, [path]: now }));
      });
    }
    return () => {
      live = false;
    };
  }, [key]);
  return listed;
}

/** A listing's files, unless it's gone or failed. */
const filesOf = (l: Listed | undefined) =>
  l && "files" in l ? l : l === null ? null : undefined;

/** The mods every seed gets, top first: added from a folder picker,
 * switched on and off, dragged into order and removed (the folder stays).
 * Each row says what it shares with the mods above it. */
export function ModsList() {
  const [mods] = useConfig.usePath("config.overlays");
  const listed = useListings(mods.map((m) => m.path));
  const save = useRequestState();
  const sensors = useSensors(
    useSensor(PointerSensor, { activationConstraint: { distance: 4 } }),
    useSensor(KeyboardSensor, {
      coordinateGetter: sortableKeyboardCoordinates,
    }),
  );
  const change = (overlays: Overlay[]) => {
    // Shown at once, so a dropped row doesn't jump back while it saves.
    useConfig.setPath("config.overlays", overlays);
    return save.run(() => saveConfig({ overlays }));
  };
  const add = () =>
    save.run(async () => {
      const path = await open({ directory: true });
      if (!path || mods.some((m) => m.path === path)) return;
      await saveConfig({ overlays: [...mods, { path, on: true }] });
    });
  const dropped = ({ active, over }: DragEndEvent) => {
    if (!over || active.id === over.id) return;
    const at = (id: unknown) => mods.findIndex((m) => m.path === id);
    change(arrayMove(mods, at(active.id), at(over.id)));
  };
  const shared = overlaps(
    mods,
    Object.fromEntries(mods.map((m) => [m.path, filesOf(listed[m.path])])),
  );
  const field = APP_FIELDS.mods;
  return (
    <Field label={field.label} hint={field.description}>
      {mods.length > 0 && (
        <DndContext
          sensors={sensors}
          collisionDetection={closestCenter}
          onDragEnd={dropped}
        >
          <SortableContext
            items={mods.map((m) => m.path)}
            strategy={verticalListSortingStrategy}
          >
            <ul className="flex flex-col divide-y divide-line rounded-md border border-line">
              {mods.map((mod, i) => (
                <ModRow
                  key={mod.path}
                  mod={mod}
                  listed={listed[mod.path]}
                  overlap={shared[i] ?? null}
                  toggle={(on) =>
                    change(mods.map((m, j) => (j === i ? { ...m, on } : m)))
                  }
                  remove={() => change(mods.filter((_, j) => j !== i))}
                />
              ))}
            </ul>
          </SortableContext>
        </DndContext>
      )}
      <div>
        <Button variant="secondary" disabled={save.busy} onClick={add}>
          <Plus /> Add mod
        </Button>
      </div>
      <InlineError error={save.error} />
    </Field>
  );
}

/** Props for {@link ModRow}. */
interface ModRowProps {
  mod: Overlay;
  listed: Listed | undefined;
  overlap: Overlap | null;
  toggle: (on: boolean) => void;
  remove: () => void;
}

/** One mod: a handle to drag it by, its name and folder, how many files
 * it has, its switch and Remove, and under them what to know about it. */
function ModRow({ mod, listed, overlap, toggle, remove }: ModRowProps) {
  const name = modName(mod.path);
  const sort = useSortable({ id: mod.path });
  const files = filesOf(listed);
  return (
    <li
      ref={sort.setNodeRef}
      style={{
        transform: CSS.Transform.toString(sort.transform),
        transition: sort.transition,
      }}
      className={cn(
        "flex flex-col gap-2 bg-surface px-3 py-2",
        sort.isDragging && "relative z-10 shadow-md",
      )}
    >
      <div className="flex items-center gap-2">
        <button
          type="button"
          ref={sort.setActivatorNodeRef}
          {...sort.attributes}
          {...sort.listeners}
          aria-label={`Move ${name}`}
          className="cursor-grab touch-none rounded text-ink-muted outline-none focus-visible:ring-2 focus-visible:ring-ring active:cursor-grabbing"
        >
          <GripVertical className="size-4" />
        </button>
        <div className={cn("min-w-0 flex-1", !mod.on && "opacity-60")}>
          <div className="truncate font-medium text-sm">{name}</div>
          <div className="type-mono truncate text-ink-muted text-xs">
            {mod.path}
          </div>
        </div>
        {files && (
          <span className="text-ink-muted text-xs tabular-nums">
            {count(files.files.length, "file")}
          </span>
        )}
        <Switch
          checked={mod.on}
          onCheckedChange={toggle}
          aria-label={`Use ${name}`}
        />
        <TipButton
          variant="ghost"
          label={`Remove ${name}`}
          tip="Take it off the list. The folder stays."
          onClick={remove}
        >
          <X />
        </TipButton>
      </div>
      {files === null && (
        <Callout tone="danger" icon={FolderX}>
          Folder not found: seeds skip it
        </Callout>
      )}
      {listed && "error" in listed && <InlineError error={listed.error} />}
      {files?.code && (
        <Callout icon={Code}>
          Its code patches (exefs) aren't applied, only its files
        </Callout>
      )}
      {overlap && (
        <Callout tone="gold" icon={CircleAlert}>
          {count(overlap.count, "file")} also in {overlap.winner}:{" "}
          {overlap.winner} wins
        </Callout>
      )}
    </li>
  );
}
