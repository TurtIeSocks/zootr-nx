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
import { HardDrive, type LucideIcon, Palette, Sparkles } from "lucide-react";
import { type Dispatch, type SetStateAction, useMemo, useState } from "react";
import type { Overlay } from "@/bindings";
import { Card } from "@/components/card";
import { MOD_FIELDS } from "@/lib/app-fields";
import { filesOf, overlaps } from "@/lib/mods";
import { RequestProvider } from "@/lib/request-provider";
import { AddModButton } from "@/routes/settings/add-mod-button";
import { ListingsContext } from "@/routes/settings/listings-context";
import { ModRow } from "@/routes/settings/mod-row";
import { useChangeMods } from "@/routes/settings/use-change-mods";
import { useListings } from "@/routes/settings/use-listings";
import { useDraft } from "@/stores/draft";

/** The mods the scope's seeds get as a stack read top-down, the top
 * winning: Colors and Audio, the seed, the mods (added from a folder
 * picker, switched on and off, dragged into order and removed, the folder
 * staying) and the game. Each mod says what it changes and what it shares
 * with the mods above it. */
export function ModsList() {
  return (
    <div id={MOD_FIELDS.mods.id} data-reveal>
      <LoadOrder />
    </div>
  );
}

/** The load order's card, counting the mods on. Subscribes to the draft's
 * mods. */
function LoadOrder() {
  const saved = useDraft((s) => s.config.overlays);
  // The list as dropped or switched, until its save settles, so a row
  // doesn't jump back meanwhile.
  const [shown, setShown] = useState<Overlay[] | null>(null);
  const mods = shown ?? saved;
  const on = mods.filter((m) => m.on).length;
  return (
    <Card
      title="Load order"
      description="Top wins. Drag a mod to move it; where two change the same thing, the higher one's stays."
      meta={mods.length > 0 && `${on} of ${mods.length} on`}
    >
      <RequestProvider>
        <ModStack mods={mods} setShown={setShown} />
      </RequestProvider>
    </Card>
  );
}

/** Props for {@link ModStack} and {@link ModRows}. */
interface ModsProps {
  /** The list as shown now: the draft's, or the one just dropped. */
  mods: Overlay[];
  setShown: Dispatch<SetStateAction<Overlay[] | null>>;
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

/** The stack inside the card: the fixed layers around the mods, which can
 * be dragged into order. */
function ModStack({ mods, setShown }: ModsProps) {
  const change = useChangeMods(setShown);
  const sensors = useSensors(
    useSensor(PointerSensor, { activationConstraint: { distance: 4 } }),
    useSensor(KeyboardSensor, {
      coordinateGetter: sortableKeyboardCoordinates,
    }),
  );
  const dropped = ({ active, over }: DragEndEvent) => {
    if (!over || active.id === over.id) return;
    const at = (id: unknown) => mods.findIndex((m) => m.path === id);
    change(arrayMove(mods, at(active.id), at(over.id)));
  };
  return (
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
          <ModRows mods={mods} setShown={setShown} />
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
  );
}

/** A card for each mod, with what each shares with the mods above it.
 * Lists each folder's files, for the cards to read. */
function ModRows({ mods, setShown }: ModsProps) {
  const listed = useListings(mods.map((m) => m.path));
  const shared = useMemo(
    () =>
      overlaps(
        mods,
        Object.fromEntries(mods.map((m) => [m.path, filesOf(listed[m.path])])),
      ),
    [mods, listed],
  );
  return (
    <ListingsContext value={{ listed, shared }}>
      {mods.map((mod, at) => (
        <ModRow key={mod.path} mods={mods} at={at} setShown={setShown} />
      ))}
    </ListingsContext>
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
