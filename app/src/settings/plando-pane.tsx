import { Loader2, Map as MapIcon, Table2, X } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { commands, type PlandoCheck, type PlandoOptions } from "@/bindings";
import { CardHeader, CardNote } from "@/components/card";
import { DataTable } from "@/components/data-table";
import { FolderCount, FolderTabs } from "@/components/folder-tabs";
import { NameField } from "@/components/name-field";
import { DumpError } from "@/components/needs-dump";
import { SavedSets } from "@/components/saved-sets";
import { Tip } from "@/components/tip";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { call, message } from "@/lib/api";
import { count } from "@/lib/format";
import {
  checkLabels,
  itemLabels,
  type Plando,
  place,
  unplace,
} from "@/lib/plando";
import { useRequest } from "@/lib/request";
import { RequestProvider } from "@/lib/request-provider";
import { useScope } from "@/lib/scope";
import { ItemField } from "@/settings/plando-item-field";
import { PlandoMap } from "@/settings/plando-map";
import { NeedsSetting } from "@/settings/plando-parts";
import { PaneResetButton } from "@/settings/reset-button";
import { useSaveDraft } from "@/settings/use-save-config";
import { useSettingLabel } from "@/settings/use-setting-label";
import { PageHeader } from "@/shell/page-header";
import { useConfig, useDevTools } from "@/stores/config";
import { useDraft } from "@/stores/draft";
import { useUi } from "@/stores/ui";

/** The plando draft the next seed gets, and the saved plandos to load into
 * it or keep it as. */
export function PlandoPane() {
  return (
    <RequestProvider>
      <PageHeader
        title="Plando"
        defaults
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

/** What the draft can pick from with the current settings, kept while a
 * newer read is on its way so the table doesn't blink on each edit. */
function useOptions(plando: Plando) {
  const settings = useDraft((s) => s.config.settings);
  const scope = useScope();
  const [game] = useConfig.usePath("config.game");
  const [options, setOptions] = useState<PlandoOptions>();
  const [error, setError] = useState<string>();
  const [loading, setLoading] = useState(true);

  // biome-ignore lint/correctness/useExhaustiveDependencies: reads again whenever the draft, the settings or the dump change
  useEffect(() => {
    let live = true;
    setLoading(true);
    call(commands.plandoOptions(scope))
      .then((o) => {
        if (!live) return;
        setOptions(o);
        setError(undefined);
      })
      .catch((e) => live && setError(message(e)))
      .finally(() => live && setLoading(false));
    return () => {
      live = false;
    };
  }, [plando, settings, game, scope]);

  return { options, error, loading };
}

/** The draft: its pins as a table with a row to pin an item, or on the
 * map, in folders, and the deal's error over both. */
function Draft() {
  const pins = usePins();
  const { options, error, loading } = useOptions(pins);
  const [view, setView] = useUi.usePath("plando.view");
  const n = Object.keys(pins).length;
  return (
    <>
      <DumpError error={error ?? options?.error ?? undefined} />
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
                  <AddRow options={options} loading={loading} />
                </div>
                <Placements plando={pins} options={options} />
              </>
            ),
          },
          {
            id: "map",
            label: "Map",
            icon: MapIcon,
            panel: (
              <div className="p-4">
                <PlandoMap plando={pins} options={options} />
              </div>
            ),
          },
        ]}
      />
    </>
  );
}

/** Props for {@link AddRow}. */
interface AddRowProps {
  options?: PlandoOptions;
  loading: boolean;
}

/** Pick a check and an item, then Pin. Pinning a check already pinned
 * replaces its item. */
function AddRow({ options, loading }: AddRowProps) {
  const store = useSaveDraft();
  const { busy } = useRequest();
  const label = useSettingLabel();
  const [check, setCheck] = useState("");
  const [item, setItem] = useState("");
  const checks = useMemo(() => checkLabels(options?.checks ?? []), [options]);
  const items = useMemo(() => itemLabels(options?.items ?? []), [options]);
  const picked = checks.get(check.trim());
  const needs = picked?.needs;
  const hash = needs ? undefined : picked?.hash;
  const actor = items.get(item.trim())?.actor;
  const pin = () => {
    if (!hash || !actor) return;
    void store(place(hash, actor));
    setCheck("");
    setItem("");
  };
  const reading = loading && !options;
  return (
    <div className="flex flex-col gap-1.5">
      <p className="font-medium text-[13px] text-ink leading-[18px]">
        Pin an Item
      </p>
      <div className="flex gap-2">
        <NameField
          label="Check"
          placeholder={reading ? "Reading the game…" : "Check"}
          names={[...checks.keys()]}
          value={check}
          onChange={setCheck}
          onEnter={pin}
          note={(n) => {
            const off = checks.get(n)?.needs;
            return off ? `needs ${label(off)}` : undefined;
          }}
        />
        <ItemField
          items={items}
          value={item}
          onChange={setItem}
          onEnter={pin}
        />
        <Button
          variant="secondary"
          disabled={busy || !hash || !actor}
          onClick={pin}
        >
          {reading && <Loader2 className="animate-spin" />}
          Pin
        </Button>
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

/** Where a pinned check sorts: by area then place, unknown ones last. */
const sortKey = (check?: PlandoCheck) =>
  check ? `${check.area}\n${check.place}` : "\uffff";

/** Props for {@link Placements}. */
interface PlacementsProps {
  plando: Plando;
  options?: PlandoOptions;
}

/** What the plando pins, by area then check. A check these settings don't
 * deal says so. */
function Placements({ plando, options }: PlacementsProps) {
  const devTools = useDevTools();
  const store = useSaveDraft();
  const { busy } = useRequest();
  const setting = useSettingLabel();
  const checks = new Map(options?.checks.map((c) => [c.hash, c]));
  const items = new Map(options?.items.map((i) => [i.actor, i.name]));
  const rows = Object.entries(plando)
    .map(([hash, actor]) => ({
      hash,
      check: checks.get(hash),
      item: items.get(actor) ?? actor,
    }))
    .sort((a, b) => sortKey(a.check).localeCompare(sortKey(b.check)));

  return (
    <section className="border-line border-t">
      <CardHeader title="Pinned" meta={count(rows.length, "check")} />
      {rows.length === 0 ? (
        <CardNote>Nothing pinned yet. Generate shuffles every check.</CardNote>
      ) : (
        <DataTable
          inset={4}
          bodyClassName="[&_tr:last-child_td]:border-b-0"
          head={
            <>
              <th>Area</th>
              <th>Check</th>
              <th>Vanilla</th>
              <th>Pinned</th>
              <th>
                <span className="sr-only">Remove</span>
              </th>
            </>
          }
        >
          {rows.map(({ hash, check, item }) => {
            const label = check?.place ?? hash;
            return (
              <tr key={hash} className="hover:bg-surface-hover">
                <td>{check?.area ?? "—"}</td>
                <Tip tip={devTools && hash}>
                  <td>
                    {label}
                    {options && (!check || check.needs) && (
                      <Badge variant="gold" className="ml-2">
                        {check?.needs
                          ? `Needs ${setting(check.needs)}`
                          : "Not dealt with these settings"}
                      </Badge>
                    )}
                  </td>
                </Tip>
                <td className="text-ink-muted">{check?.vanilla ?? "—"}</td>
                <td className="font-medium">{item}</td>
                <td className="w-px">
                  <Button
                    size="icon-sm"
                    variant="ghost"
                    aria-label={`Remove ${label}`}
                    disabled={busy}
                    onClick={() => store(unplace(hash))}
                  >
                    <X />
                  </Button>
                </td>
              </tr>
            );
          })}
        </DataTable>
      )}
    </section>
  );
}
