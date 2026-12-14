import { Loader2, Map as MapIcon, Table2 } from "lucide-react";
import { use, useMemo, useState } from "react";
import { FolderCount, FolderTabs } from "@/components/folder-tabs";
import { NameField } from "@/components/name-field";
import { DumpError } from "@/components/needs-dump";
import { PageHeader } from "@/components/page-header";
import { SavedSets } from "@/components/saved-sets";
import { Button } from "@/components/ui/button";
import { checkLabels, itemLabels, place } from "@/lib/plando";
import { useRequest } from "@/lib/request";
import { RequestProvider } from "@/lib/request-provider";
import { useSaveDraft } from "@/lib/use-save-config";
import { NeedsSetting } from "@/routes/settings/needs-setting";
import { Placements } from "@/routes/settings/placements";
import { PlandoItemField } from "@/routes/settings/plando-item-field";
import { PlandoMap } from "@/routes/settings/plando-map";
import { PlandoOptionsContext } from "@/routes/settings/plando-options-context";
import { PaneResetButton } from "@/routes/settings/shared/pane-reset-button";
import { usePlandoOptions } from "@/routes/settings/use-plando-options";
import { useSettingLabel } from "@/routes/settings/use-setting-label";
import { useDraft } from "@/stores/draft";
import { useUi } from "@/stores/ui";

/** The plando draft the next seed gets, and the saved plandos to load into
 * it or keep it as. */
export function PlandoPane() {
  return (
    <RequestProvider>
      <PageHeader
        title="Plando"
        help="plando"
        description="Pin items to checks."
        actions={<PaneResetButton pane="plando" />}
      />
      <SavedSets
        kind="place"
        id="plando-saved"
        words={{
          label: "Saved Plandos",
          hint: "Picking one loads its pins below, replacing them. Save keeps the pins below under the name, replacing a saved plando with that name",
          noun: "plando",
          unit: "pin",
          empty: "No pins, so the next seed shuffles every check",
          unsaved: "Not saved. The next seed still gets these pins",
        }}
      />
      <Draft />
    </RequestProvider>
  );
}

/** The draft's pins. */
const usePins = () => useDraft((s) => s.config.place);

/** The draft: its pins as a table with a row to pin an item, or on the
 * map, in folders, and the deal's error over both. Reads what the draft
 * can pick from once, for the parts below it. Subscribes to the draft's
 * pins, which the read follows. */
function Draft() {
  const load = usePlandoOptions(usePins());

  return (
    <PlandoOptionsContext value={load}>
      <OptionsError />
      <PinTabs />
    </PlandoOptionsContext>
  );
}

/** The error of reading the game, or the one it reported. */
function OptionsError() {
  const { options, error } = use(PlandoOptionsContext);

  return <DumpError error={error ?? options?.error ?? undefined} />;
}

/** The pins as a table or on the map, in folders. Subscribes to the pins,
 * which it counts, and to the view last left. */
function PinTabs() {
  const [view, setView] = useUi.usePath("plando.view");

  const pins = usePins();

  const n = Object.keys(pins).length;

  return (
    <FolderTabs
      label="Show pins as"
      value={view}
      onValueChange={setView}
      tabs={[
        {
          id: "table",
          label: "Table",
          icon: Table2,
          meta: n > 0 && <FolderCount n={n} />,
          panel: (
            <>
              <div className="p-4">
                <AddRow />
              </div>
              <Placements />
            </>
          ),
        },
        {
          id: "map",
          label: "Map",
          icon: MapIcon,
          panel: (
            <div className="p-4">
              <PinnedMap />
            </div>
          ),
        },
      ]}
    />
  );
}

/** The pins on the map. Subscribes to the draft's pins. */
function PinnedMap() {
  const { options } = use(PlandoOptionsContext);

  return <PlandoMap plando={usePins()} options={options} />;
}

/** Pick a check and an item, then Pin. Pinning a check already pinned
 * replaces its item. */
function AddRow() {
  const { options, loading } = use(PlandoOptionsContext);
  const store = useSaveDraft();

  // biome-ignore lint/plugin: the check field writes it and the pin button and the hint read it, siblings under this one
  const [check, setCheck] = useState("");
  // biome-ignore lint/plugin: the item field writes it and the pin button and the hint read it, siblings under this one
  const [item, setItem] = useState("");

  const reading = loading && !options;

  const checks = useMemo(() => checkLabels(options?.checks ?? []), [options]);

  const picked = checks.get(check.trim());
  const needs = picked?.needs;
  const hash = needs ? undefined : picked?.hash;

  const items = useMemo(() => itemLabels(options?.items ?? []), [options]);

  const actor = items.get(item.trim())?.actor;
  const pin = () => {
    if (!hash || !actor) return;
    void store(place(hash, actor));
    setCheck("");
    setItem("");
  };

  return (
    <div className="flex flex-col gap-1.5">
      <p className="font-medium text-[13px] text-ink leading-[18px]">
        Pin an Item
      </p>
      <div className="flex gap-2">
        <CheckField
          reading={reading}
          checks={checks}
          value={check}
          onChange={setCheck}
          onEnter={pin}
        />
        <PlandoItemField
          items={items}
          value={item}
          onChange={setItem}
          onEnter={pin}
        />
        <AddButton reading={reading} disabled={!hash || !actor} onClick={pin} />
      </div>
      {needs ? (
        <NeedsSetting setting={needs} />
      ) : (
        <p className="text-ink-muted text-xs">
          {check.trim() && !hash
            ? "Not a check the game has. Pick one from the list"
            : item.trim() && !actor
              ? "Not an item the pool holds. Pick one from the list"
              : "Checks your settings leave out say which setting deals them"}
        </p>
      )}
    </div>
  );
}

/** Props for {@link CheckField}. */
interface CheckFieldProps {
  /** The game is still being read. */
  reading: boolean;
  checks: ReturnType<typeof checkLabels>;
  value: string;
  onChange: (v: string) => void;
  onEnter: () => void;
}

/** The check picker: a check the settings leave out says which setting
 * deals it. Subscribes to the settings' labels. */
function CheckField({
  reading,
  checks,
  value,
  onChange,
  onEnter,
}: CheckFieldProps) {
  const label = useSettingLabel();

  return (
    <NameField
      label="Check"
      placeholder={reading ? "Reading the game…" : "Check"}
      names={[...checks.keys()]}
      value={value}
      onChange={onChange}
      onEnter={onEnter}
      note={(n) => {
        const off = checks.get(n)?.needs;
        return off ? `needs ${label(off)}` : undefined;
      }}
    />
  );
}

/** Props for {@link AddButton}. */
interface AddButtonProps {
  reading: boolean;
  /** There's nothing to pin yet. */
  disabled: boolean;
  onClick: () => void;
}

/** Pins the pair picked. Subscribes to the request, which holds it off. */
function AddButton({ reading, disabled, onClick }: AddButtonProps) {
  const { busy } = useRequest();

  return (
    <Button variant="secondary" disabled={busy || disabled} onClick={onClick}>
      {reading && <Loader2 className="animate-spin" />}
      Pin
    </Button>
  );
}
