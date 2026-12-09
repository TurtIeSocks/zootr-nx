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
  verticalListSortingStrategy,
} from "@dnd-kit/sortable";
import { open } from "@tauri-apps/plugin-dialog";
import {
  FolderPlus,
  HardDrive,
  type LucideIcon,
  Palette,
  Sparkles,
} from "lucide-react";
import { type ComponentProps, useEffect, useState } from "react";
import { commands, type Overlay } from "@/bindings";
import { Card } from "@/components/card";
import { Button } from "@/components/ui/button";
import { call } from "@/lib/api";
import { useRequestState } from "@/lib/request";
import { useScope } from "@/lib/scope";
import { MOD_FIELDS } from "@/settings/app-fields";
import { ModCard } from "@/settings/mod-card";
import {
  filesOf,
  type Listed,
  modName,
  overlaps,
  textLines,
} from "@/settings/mods";
import { saveDraft, useDraft } from "@/stores/draft";
import { useSeeds } from "@/stores/seeds";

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

/** Props for {@link AddModButton}. */
type AddModProps = Pick<ComponentProps<typeof Button>, "variant">;

/** Picks a mod's folder and puts it at the bottom of the scope's list,
 * unless it's there already. */
export function AddModButton({ variant }: AddModProps) {
  const mods = useDraft((s) => s.config.overlays);
  const scope = useScope();
  const save = useRequestState();
  const add = () =>
    save.run(async () => {
      const path = await open({ directory: true });
      if (!path || mods.some((m) => m.path === path)) return;
      await saveDraft({ overlays: [...mods, { path, on: true }] }, scope);
    });
  return (
    <Button variant={variant} disabled={save.busy} onClick={add}>
      <FolderPlus /> Add mod
    </Button>
  );
}

/** A fixed layer of the stack: dashed, with no controls. */
function Layer(props: {
  icon: LucideIcon;
  name: string;
  about: string;
  tag?: string;
}) {
  const { icon: Icon, name, about, tag } = props;
  return (
    <li className="grid grid-cols-[20px_minmax(0,1fr)_auto] items-center gap-2.5 rounded-md border border-line-strong border-dashed px-3 py-2.5 text-[13px]">
      <Icon aria-hidden className="size-4 justify-self-center text-ink-faint" />
      <span className="min-w-0 text-ink-faint text-[12.5px]">
        <b className="font-medium text-ink-muted">{name}</b> · {about}
      </span>
      {tag && (
        <span className="font-semibold text-[11px] text-ink-faint uppercase tracking-[0.06em]">
          {tag}
        </span>
      )}
    </li>
  );
}

/** The mods the scope's seeds get as a stack read top-down, the top
 * winning: Colors and Audio, the seed, the mods (added from a folder
 * picker, switched on and off, dragged into order and removed, the folder
 * staying) and the game. Each mod says what it changes and what it shares
 * with the mods above it. */
export function ModsList() {
  const saved = useDraft((s) => s.config.overlays);
  // The list as dropped or switched, until its save settles, so a row
  // doesn't jump back meanwhile.
  const [shown, setShown] = useState<Overlay[] | null>(null);
  const mods = shown ?? saved;
  const scope = useScope();
  const listed = useListings(mods.map((m) => m.path));
  const [notes] = useSeeds.usePath("modNotes");
  const save = useRequestState();
  const sensors = useSensors(
    useSensor(PointerSensor, { activationConstraint: { distance: 4 } }),
    useSensor(KeyboardSensor, {
      coordinateGetter: sortableKeyboardCoordinates,
    }),
  );
  const change = (overlays: Overlay[]) => {
    setShown(overlays);
    return save
      .run(() => saveDraft({ overlays }, scope))
      .finally(() => setShown(null));
  };
  const locate = (i: number) =>
    save.run(async () => {
      const path = await open({ directory: true });
      if (!path || mods.some((m) => m.path === path)) return;
      await saveDraft(
        { overlays: mods.map((m, j) => (j === i ? { ...m, path } : m)) },
        scope,
      );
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
  const field = MOD_FIELDS.mods;
  const on = mods.filter((m) => m.on).length;
  return (
    <div id={field.id} data-reveal>
      <Card
        title="Load order"
        description="Top wins. Drag a mod to move it; where two change the same thing, the higher one's stays."
        meta={mods.length > 0 && `${on} of ${mods.length} on`}
      >
        <DndContext
          sensors={sensors}
          collisionDetection={closestCenter}
          onDragEnd={dropped}
        >
          <SortableContext
            items={mods.map((m) => m.path)}
            strategy={verticalListSortingStrategy}
          >
            <ul className="flex flex-col gap-1.5 p-4 pt-2">
              <Layer
                icon={Palette}
                name="Your colors and audio"
                about="always on top"
                tag="Top"
              />
              <Layer
                icon={Sparkles}
                name="The seed"
                about="item names, hints, chests and everything the randomizer changes"
              />
              {mods.map((mod, i) => (
                <ModCard
                  key={mod.path}
                  mod={mod}
                  listed={listed[mod.path]}
                  overlap={shared[i] ?? null}
                  lines={textLines(notes, modName(mod.path))}
                  toggle={(on) =>
                    change(mods.map((m, j) => (j === i ? { ...m, on } : m)))
                  }
                  remove={() => change(mods.filter((_, j) => j !== i))}
                  reveal={() =>
                    save.run(() => call(commands.revealMod(mod.path)))
                  }
                  locate={() => locate(i)}
                />
              ))}
              {mods.length === 0 && <Empty />}
              <Layer
                icon={HardDrive}
                name="The game"
                about="your dump, with the 1.1.1 update"
                tag="Bottom"
              />
            </ul>
          </SortableContext>
        </DndContext>
      </Card>
    </div>
  );
}

/** The dashed row that stands where the mods would be. */
function Empty() {
  return (
    <li className="flex items-center justify-between gap-3 rounded-md border border-line-strong border-dashed px-3 py-2.5 text-[12.5px] text-ink-muted">
      No mods yet. Pick a folder to layer under the seed.
      <AddModButton variant="secondary" />
    </li>
  );
}
