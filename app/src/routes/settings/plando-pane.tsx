import { Loader2, Map as MapIcon, Table2 } from "lucide-react";
import { type ReactNode, use, useEffect, useMemo } from "react";
import { FolderCount, FolderTabs } from "@/components/folder-tabs";
import { NameField } from "@/components/name-field";
import { DumpError } from "@/components/needs-dump";
import { PageHeader } from "@/components/page-header";
import { SavedSets } from "@/components/saved-sets";
import { Button } from "@/components/ui/button";
import { checkLabels, itemLabels, place } from "@/lib/plando";
import { useBusy } from "@/lib/request";
import { RequestProvider } from "@/lib/request-provider";
import { useSaveDraft } from "@/lib/use-save-config";
import { NeedsSetting } from "@/routes/settings/needs-setting";
import { Placements } from "@/routes/settings/placements";
import { PlandoItemField } from "@/routes/settings/plando-item-field";
import { PlandoLabelsContext } from "@/routes/settings/plando-labels-context";
import { PlandoMap } from "@/routes/settings/plando-map";
import { PlandoOptionsContext } from "@/routes/settings/plando-options-context";
import { PaneResetButton } from "@/routes/settings/shared/pane-reset-button";
import { usePlandoOptions } from "@/routes/settings/use-plando-options";
import { useSettingLabel } from "@/routes/settings/use-setting-label";
import { useDraft } from "@/stores/draft";
import { useShell } from "@/stores/shell";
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
                <PlandoLabelsProvider>
                  <AddRow />
                </PlandoLabelsProvider>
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

/** Gives the add row's parts the checks and items to pick by, each under
 * its label. Reads what the draft can pick from, so one change of it builds
 * the maps once for the row. */
function PlandoLabelsProvider({ children }: { children: ReactNode }) {
  const { options } = use(PlandoOptionsContext);

  const labels = useMemo(
    () => ({
      checks: checkLabels(options?.checks ?? []),
      items: itemLabels(options?.items ?? []),
    }),
    [options],
  );

  return <PlandoLabelsContext value={labels}>{children}</PlandoLabelsContext>;
}

/** The check typed, if it names one the settings deal. */
const pickedCheck = (checks: ReturnType<typeof checkLabels>, typed: string) =>
  checks.get(typed.trim());

/** Pins the pair typed, if it names a check and an item, and clears them.
 * Reads them as it's called. */
function usePin() {
  const store = useSaveDraft();
  const { checks, items } = use(PlandoLabelsContext);

  return () => {
    const { check = "", item = "" } =
      useShell.getState().settings?.plando?.add ?? {};
    const picked = pickedCheck(checks, check);
    const hash = picked?.needs ? undefined : picked?.hash;
    const actor = items.get(item.trim())?.actor;
    if (!hash || !actor) return;
    void store(place(hash, actor));
    useShell.setPath("settings.plando.add", undefined);
  };
}

/** Pick a check and an item, then Pin. Pinning a check already pinned
 * replaces its item. What's typed is kept in the shell store while the row
 * is drawn. */
function AddRow() {
  useEffect(() => () => useShell.setPath("settings.plando.add", undefined), []);

  return (
    <div className="flex flex-col gap-1.5">
      <p className="font-medium text-[13px] text-ink leading-[18px]">
        Pin an Item
      </p>
      <div className="flex gap-2">
        <CheckField />
        <ItemField />
        <AddButton />
      </div>
      <AddNote />
    </div>
  );
}

/** The item picker. Subscribes to the item typed. */
function ItemField() {
  const item = useShell((s) => s.settings?.plando?.add?.item ?? "");

  const { items } = use(PlandoLabelsContext);
  const pin = usePin();

  return (
    <PlandoItemField
      items={items}
      value={item}
      onChange={(next) => useShell.setPath("settings.plando.add.item", next)}
      onEnter={pin}
    />
  );
}

/** What's under the row: the setting a check needs, or what to fix about
 * what's typed. Subscribes to the check and the item typed. */
function AddNote() {
  const check = useShell((s) => s.settings?.plando?.add?.check ?? "");
  const item = useShell((s) => s.settings?.plando?.add?.item ?? "");

  const { checks, items } = use(PlandoLabelsContext);

  const picked = pickedCheck(checks, check);
  const needs = picked?.needs;
  const hash = needs ? undefined : picked?.hash;
  const actor = items.get(item.trim())?.actor;

  return needs ? (
    <NeedsSetting setting={needs} />
  ) : (
    <p className="text-ink-muted text-xs">
      {check.trim() && !hash
        ? "Not a check the game has. Pick one from the list"
        : item.trim() && !actor
          ? "Not an item the pool holds. Pick one from the list"
          : "Checks your settings leave out say which setting deals them"}
    </p>
  );
}

/** The check picker: a check the settings leave out says which setting
 * deals it. Subscribes to the check typed and to the settings' labels. */
function CheckField() {
  const value = useShell((s) => s.settings?.plando?.add?.check ?? "");

  const { options, loading } = use(PlandoOptionsContext);
  const label = useSettingLabel();
  const { checks } = use(PlandoLabelsContext);
  const pin = usePin();

  const reading = loading && !options;

  return (
    <NameField
      label="Check"
      placeholder={reading ? "Reading the game…" : "Check"}
      names={[...checks.keys()]}
      value={value}
      onChange={(next) => useShell.setPath("settings.plando.add.check", next)}
      onEnter={pin}
      note={(n) => {
        const off = checks.get(n)?.needs;
        return off ? `needs ${label(off)}` : undefined;
      }}
    />
  );
}

/** Pins the pair typed, once it names a check the settings deal and an
 * item. Subscribes to what's typed and to the request, which holds it off. */
function AddButton() {
  const { checks, items } = use(PlandoLabelsContext);

  const disabled = useShell((s) => {
    const { check = "", item = "" } = s.settings?.plando?.add ?? {};
    const picked = pickedCheck(checks, check);
    return !!picked?.needs || !picked?.hash || !items.get(item.trim())?.actor;
  });

  const { options, loading } = use(PlandoOptionsContext);
  const busy = useBusy();
  const pin = usePin();

  const reading = loading && !options;

  return (
    <Button variant="secondary" disabled={busy || disabled} onClick={pin}>
      {reading && <Loader2 className="animate-spin" />}
      Pin
    </Button>
  );
}
