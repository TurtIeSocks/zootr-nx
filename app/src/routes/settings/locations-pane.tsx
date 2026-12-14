import { ChevronsDownUp, ChevronsUpDown } from "lucide-react";
import { memo, use, useEffect, useMemo } from "react";
import { DumpError } from "@/components/needs-dump";
import { PageHeader } from "@/components/page-header";
import { SearchInput } from "@/components/search-input";
import { Button } from "@/components/ui/button";
import { byArea, listable } from "@/lib/exclude";
import { count } from "@/lib/format";
import { RequestProvider } from "@/lib/request-provider";
import { LocationsColumn } from "@/routes/settings/locations-column";
import {
  LocationsContext,
  NONE_OPEN,
} from "@/routes/settings/locations-context";
import { PaneResetButton } from "@/routes/settings/shared/pane-reset-button";
import { ShownChecks } from "@/routes/settings/shown-checks";
import { usePlandoOptions } from "@/routes/settings/use-plando-options";
import { useDraft } from "@/stores/draft";
import { useShell } from "@/stores/shell";

/** The pins aren't this pane's: reading the options again when they change
 * would only redraw a list that stays the same. */
const NO_PINS = {};

/** The locations the next seed leaves to filler: the checks the draft's
 * settings deal, in two columns, Included and Excluded. */
export function LocationsPane() {
  return (
    <RequestProvider>
      <PageHeader
        title="Locations"
        description="Pick checks that only ever hold filler."
        actions={<PaneResetButton pane="locations" />}
      />
      <Draft />
    </RequestProvider>
  );
}

/** The checks the draft's settings let the list hold, with the filter and
 * which areas are open, both kept in the shell store while the pane is
 * drawn. Each column reads them itself. */
function Draft() {
  const { options, error, loading } = usePlandoOptions(NO_PINS);

  const reading = loading && !options;
  const failed = error ?? options?.error ?? undefined;

  const checks = useMemo(() => listable(options?.checks ?? []), [options]);

  const loaded = useMemo(
    () => ({ checks, error: failed, reading }),
    [checks, failed, reading],
  );

  // The filter and the open areas start again each time the pane is drawn.
  useEffect(() => () => useShell.setPath("settings.locations", undefined), []);

  return (
    <LocationsContext value={loaded}>
      <LocationsError />
      <div className="flex items-center gap-2 px-1">
        <FilterInput />
        <OpenAll />
      </div>
      <ShownChecks>
        <div className="grid grid-cols-2 gap-4">
          {(["exclude", "include"] as const).map((move) => (
            <LocationsColumn key={move} move={move} />
          ))}
        </div>
      </ShownChecks>
      <Resting />
    </LocationsContext>
  );
}

/** The error of reading the game, or the one it reported. */
function LocationsError() {
  const { error } = use(LocationsContext);

  return <DumpError error={error} />;
}

/** The filter over the checks. Subscribes to it. */
function FilterInput() {
  const query = useShell((s) => s.settings?.locations?.query ?? "");

  return (
    <SearchInput
      label="Filter checks"
      placeholder="Filter by area or check"
      value={query}
      onChange={(next) => useShell.setPath("settings.locations.query", next)}
      boxClassName="flex-1"
    />
  );
}

/** Opens every area, or closes them all once every one is open. Subscribes
 * to the areas that are open. */
function OpenAll() {
  const open = useShell((s) => s.settings?.locations?.open ?? NONE_OPEN);

  const { checks } = use(LocationsContext);

  const areas = useMemo(() => byArea(checks).map((a) => a.area), [checks]);

  const everyOpen = areas.length > 0 && areas.every((a) => open.has(a));

  return (
    <Button
      variant="secondary"
      disabled={areas.length === 0}
      onClick={() =>
        useShell.setPath(
          "settings.locations.open",
          everyOpen ? new Set() : new Set(areas),
        )
      }
    >
      {everyOpen ? <ChevronsDownUp /> : <ChevronsUpDown />}
      {everyOpen ? "Collapse all" : "Open all"}
    </Button>
  );
}

/** Says how many listed names the settings don't deal, or no check has:
 * kept on the list, and ignored. */
const Resting = memo(function Resting() {
  const { checks } = use(LocationsContext);
  const listed = useDraft((s) => s.config.exclude);

  const dealt = new Set(checks.map((c) => c.name));
  const resting = listed.filter((n) => !dealt.has(n)).length;

  return (
    resting > 0 && (
      <p className="px-1 text-ink-muted text-xs">
        {count(resting, "excluded check")} {resting === 1 ? "isn't" : "aren't"}{" "}
        dealt with these settings. {resting === 1 ? "It stays" : "They stay"} on
        the list, and count again once a setting deals{" "}
        {resting === 1 ? "it" : "them"}.
      </p>
    )
  );
});
