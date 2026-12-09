import { Check } from "lucide-react";
import { useState } from "react";
import type { RunRow } from "@/bindings";
import { DriftReview } from "@/components/drift-review";
import { Help } from "@/components/help";
import { SearchInput } from "@/components/search-input";
import { SwitchField } from "@/components/toggle-field";
import { ChangedDot } from "@/components/ui/badge";
import { type FullTest, testOn, testParts } from "@/lib/config";
import { count } from "@/lib/format";
import { savedAs } from "@/lib/plando";
import { cn } from "@/lib/utils";
import { type ExtraView, Tiles } from "@/play/build-tiles";
import { useRunDrift } from "@/play/run-drift";
import { MOD_FIELDS } from "@/settings/app-fields";
import { modName } from "@/settings/mods";
import { useConfig, useDevTools } from "@/stores/config";
import { useDraft } from "@/stores/draft";
import { type DriftView, driftWords } from "@/stores/scope-drift";

/** What the run builds with, or built with once it started: a tile per
 * settings group, then the extras. Unstarted, a tile opens its page and the
 * pill counts what changed since its seed. Started, nothing can change, so
 * the tiles open in place and can be searched. */
export function BuildOverview({ row }: { row: RunRow }) {
  const started = row.state === "started";
  const settings = useDraft((s) => s.config.settings);
  const [test] = useConfig.usePath("config.test");
  const devTools = useDevTools();
  const pins = useDraft((s) => Object.keys(s.config.place).length);
  const name = useDraft((s) => savedAs(s.config));
  const mods = useDraft((s) => s.config.overlays);
  const noTab = useDraft((s) => s.config.no_randomizer_tab);
  const drift = useRunDrift(row);
  const [query, setQuery] = useState("");
  const [defaults, setDefaults] = useState(false);
  return (
    <div className="flex flex-col gap-2.5">
      <div className="flex items-center gap-2">
        <div className="mr-auto flex items-center gap-1.5">
          <p className="type-overline">
            {started ? "Built With" : "Builds With"}
          </p>
          <Help topic="builds-with" />
        </div>
        {!started && <DriftPill drift={drift} />}
      </div>
      {started && (
        <div className="flex items-center gap-3">
          <SearchInput
            label="Search Settings"
            boxClassName="w-[260px] max-w-full"
            value={query}
            onChange={setQuery}
          />
          <SwitchField
            id="show-defaults"
            label="Show Defaults Too"
            checked={defaults}
            onChange={setDefaults}
          />
        </div>
      )}
      <Tiles
        settings={settings}
        base={started ? null : (row.seed?.settings ?? {})}
        plando={plandoView(pins, name)}
        mods={started ? modsView(mods, noTab) : undefined}
        test={devTools ? testView(test) : null}
        expanded={started}
        defaults={defaults}
        query={query}
      />
    </div>
  );
}

/** The plando's tile: its saved name and how many checks it pins. Null
 * when it pins none. */
const plandoView = (pins: number, name: string | null): ExtraView | null =>
  pins === 0
    ? null
    : {
        meta: `${pins} pinned`,
        chips: [...(name ? [name] : []), `${count(pins, "check")} pinned`],
      };

/** The mods' tile: the mods that are on, and whether the in-game Randomizer
 * tab is. */
const modsView = (
  mods: { path: string; on: boolean }[],
  noTab: boolean,
): ExtraView => {
  const on = mods.filter((m) => m.on);
  return {
    meta: on.length > 0 ? `${on.length} on` : "None",
    chips: [
      ...on.map((m) => modName(m.path)),
      `${MOD_FIELDS.randomizerTab.label}: ${noTab ? "off" : "on"}`,
    ],
  };
};

/** The test setup's tile: where it starts and what it adds. Null while
 * it changes nothing. */
const testView = (test: FullTest): ExtraView | null =>
  testOn(test)
    ? {
        meta: "On",
        chips: testParts(test, (give) => count(give.length, "item")),
      }
    : null;

/** How many settings differ from the run's seed, with Review, or that
 * nothing does. */
function DriftPill({ drift: view }: { drift: DriftView }) {
  const { changes: drift, from } = view;
  const pill =
    "inline-flex h-6 items-center gap-1.5 whitespace-nowrap rounded-full font-medium text-[12px] [&>svg]:size-[13px] [&>svg]:stroke-2";
  if (drift.length === 0) {
    return (
      <span className={cn(pill, "bg-primary-soft px-2 text-primary-ink")}>
        <Check />
        Same as {from}
      </span>
    );
  }
  return (
    <span className={cn(pill, "bg-gold-soft pr-1 pl-2 text-gold-ink")}>
      <ChangedDot />
      {driftWords(drift.length, from)}
      <DriftReview drift={view}>
        <button
          type="button"
          className="h-5 cursor-pointer rounded-full px-2 text-gold-ink hover:bg-gold-ink/10 aria-expanded:bg-gold-ink/10"
        >
          Review
        </button>
      </DriftReview>
    </span>
  );
}
