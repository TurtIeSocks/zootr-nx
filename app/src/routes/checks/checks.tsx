import { useMemo } from "react";
import { InlineError } from "@/components/callout";
import { Help } from "@/components/help";
import { LoadGate } from "@/components/load-gate";
import { Meter } from "@/components/meter";
import { NoSeed } from "@/components/no-seed";
import { PanelPage } from "@/components/page-header";
import { Tip } from "@/components/tip";
import { OptionSelect } from "@/components/ui/option-select";
import { Segmented } from "@/components/ui/segmented";
import { CheckDetail } from "@/features/check-info";
import { SORTS } from "@/lib/checks/nearby";
import { FILTERS, KNOWN_FILTERS } from "@/lib/checks/rows";
import { CheckList } from "@/routes/checks/check-list";
import { EditingText } from "@/routes/checks/editing-text";
import { FoldAll } from "@/routes/checks/fold-all";
import { Query } from "@/routes/checks/query";
import { useChecks } from "@/stores/checks";
import { usePlayingNow } from "@/stores/tracked";
import { useUi } from "@/stores/ui";

/** Every check in the open run's seed, ticked as Link opens them while it
 * plays, else as its last save has them. Why a load failed shows until
 * the checks are in. */
export function Checks() {
  const loaded = useChecks((s) => s.loaded);
  const error = useChecks((s) => (s.loaded ? undefined : s.error));

  return (
    <LoadGate loaded={loaded} error={error}>
      <Loaded />
    </LoadGate>
  );
}

/** The loaded checks, or where to make a seed when the run has none. */
function Loaded() {
  const seeded = useChecks((s) => s.id !== null);

  if (!seeded) return <NoSeed />;

  return (
    <PanelPage
      barClassName="gap-x-4"
      bar={
        <>
          <FilterPicker />
          <KnownPicker />
          <SortPicker />
          <Done />
          <span className="ml-auto flex items-center gap-2">
            <FoldAll />
            <Query />
            <Help topic="checks" />
          </span>
        </>
      }
    >
      <ChecksError />
      <CheckList />
      <CheckDetail />
      <EditingText />
    </PanelPage>
  );
}

/** Why the last load or refresh failed, under the bar. */
function ChecksError() {
  const error = useChecks((s) => s.error);

  return <InlineError error={error} className="px-3 pt-2" />;
}

/** Picks which rows show. */
function FilterPicker() {
  const [filter, setFilter] = useUi.usePath("checks.filter");

  return (
    <OptionSelect
      aria-label="Filter"
      options={FILTERS}
      value={filter}
      onValueChange={setFilter}
    />
  );
}

/** Picks what happens to the checks Link knows, on top of the filter
 * beside it. */
function KnownPicker() {
  const [known, setKnown] = useUi.usePath("checks.known");

  return (
    <OptionSelect
      aria-label="Known filter"
      options={KNOWN_FILTERS}
      value={known}
      onValueChange={setKnown}
    />
  );
}

/** Orders the areas: by name, or nearest Link first while the run plays.
 * A kept Nearest shows Area until the game is up. */
function SortPicker() {
  const [sort, setSort] = useUi.usePath("checks.sort");

  const playing = usePlayingNow();

  const options = useMemo(
    () =>
      SORTS.map((o) => (o.id === "near" ? { ...o, disabled: !playing } : o)),
    [playing],
  );

  return (
    <Tip tip={!playing && "Start the game to sort by where Link is"}>
      <span>
        <Segmented
          options={options}
          value={playing ? sort : "area"}
          onValueChange={setSort}
        />
      </span>
    </Tip>
  );
}

/** How many checks are done, of all of them. */
function Done() {
  const done = useChecks((s) => s.done);
  const total = useChecks((s) => s.total);

  return (
    <Meter value={done} max={total} className="text-[13px]">
      <span>
        <b className="font-semibold text-ink">{done}</b>/{total} done
      </span>
    </Meter>
  );
}
