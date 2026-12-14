import { useMemo } from "react";
import { commands, type FlagQuery, type Pending } from "@/bindings";
import { Segmented } from "@/components/ui/segmented";
import { call } from "@/lib/api";
import {
  type SaveTab,
  usePendingEdits,
  usePendingPresets,
} from "@/lib/save/tabs";
import { useLoad } from "@/lib/use-load";
import { FlagsTab } from "@/routes/save/flags-tab";
import { ItemsTab } from "@/routes/save/items-tab";
import { Loading } from "@/routes/save/loading";
import { PresetsTab } from "@/routes/save/presets-tab";
import { useRoute } from "@/stores/route";
import { useUi } from "@/stores/ui";

const TABS: { id: SaveTab; label: string }[] = [
  { id: "items", label: "Inventory" },
  { id: "flags", label: "Flags" },
  { id: "presets", label: "Presets" },
];

/** What a view of the slot is read with. `version` reads it again. */
interface ViewKey {
  slot: number;
  pending: Pending;
  version: number;
}

/** In a run, a view reads the run's save. */
const loadItems = ({ slot, pending }: ViewKey) =>
  call(commands.saveItems(slot, pending, useRoute.getState().run));
const loadFlags = ({ slot, pending, query }: ViewKey & { query: FlagQuery }) =>
  call(commands.saveFlags(slot, pending, query, useRoute.getState().run));
const loadPresets = (_: null) => commands.savePresets();

/** Props for {@link SlotTabs}. */
interface SlotTabsProps {
  /** Reads the slot again when it changes. */
  version: number;
}

/** Props for the loaders: {@link SlotTabsProps} and the slot they read. */
interface LoaderProps extends SlotTabsProps {
  slot: number;
}

/** The inner tabs, each a view of the slot as Save would leave it. Nothing
 * with no slot picked. It subscribes to the slot. */
export function SlotTabs({ version }: SlotTabsProps) {
  const slot = useUi((s) => s.save.slot);

  if (slot === null) return null;

  return (
    <div className="flex flex-col gap-3">
      <TabPicker />
      <TabView slot={slot} version={version} />
    </div>
  );
}

/** The tabs to pick a view by. It subscribes to the tab picked. */
function TabPicker() {
  const [tab, setTab] = useUi.usePath("save.tab");

  return (
    <Segmented
      aria-label="View"
      className="self-start"
      options={TABS}
      value={tab}
      onValueChange={setTab}
    />
  );
}

/** The view the tab picked. It subscribes to the tab. */
function TabView({ slot, version }: LoaderProps) {
  const tab = useUi((s) => s.save.tab);

  if (tab === "items") return <ItemsLoader slot={slot} version={version} />;

  if (tab === "flags") return <FlagsLoader slot={slot} version={version} />;

  if (tab === "presets") return <PresetsLoader />;

  return null;
}

/** What a view of `slot` is read with, which follows the pending edits. */
function useViewKey(slot: number, version: number): ViewKey {
  const presets = usePendingPresets();
  const edits = usePendingEdits();

  return useMemo(
    () => ({ slot, pending: { presets, edits }, version }),
    [slot, presets, edits, version],
  );
}

/** The slot's items, as it would be saved. */
function ItemsLoader({ slot, version }: LoaderProps) {
  const items = useLoad(loadItems, useViewKey(slot, version), true);

  return <Loading loaded={items}>{(v) => <ItemsTab view={v} />}</Loading>;
}

/** The slot's flags, as it would be saved, under the flag filters. */
function FlagsLoader({ slot, version }: LoaderProps) {
  const query = useUi((s) => s.save.flags);

  const viewKey = useViewKey(slot, version);

  const key = useMemo(() => ({ ...viewKey, query }), [viewKey, query]);

  const flags = useLoad(loadFlags, key, true);

  return <Loading loaded={flags}>{(v) => <FlagsTab view={v} />}</Loading>;
}

/** The presets a save can take. */
function PresetsLoader() {
  const presets = useLoad(loadPresets, null);

  return (
    <Loading loaded={presets}>{(p) => <PresetsTab presets={p} />}</Loading>
  );
}
