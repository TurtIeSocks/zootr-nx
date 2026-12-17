import { type LucideIcon, Search } from "lucide-react";
import { useMemo, useState } from "react";
import { Palette as SharedPalette } from "@/components/palette/palette";
import { matching } from "@/lib/matching";
import { searched, spots, title } from "@/routes/dev/areas";
import { openTab, TABS } from "@/routes/dev/nav";
import { apply, give, warpTo } from "@/routes/dev/requests";
import { useCanSend, useDev } from "@/stores/dev";
import { type DevTab, useUi } from "@/stores/ui";

/** The most results each group shows. */
const PER_GROUP = 4;

/** The footer's extra key, one list so the footer skips a keystroke. */
const KEYS = [{ keys: ["⇥"], label: "open in its tab" }];

/** A result: what it shows, what Enter does, and what Tab does. */
interface Hit {
  tab: Exclude<DevTab, "actors">;
  label: string;
  /** Enter sends a request, so it waits for the game. */
  sends: boolean;
  run: () => void;
}

/** The groups, in order, with their headings. */
const GROUPS: { id: Hit["tab"]; title: string }[] = [
  { id: "warp", title: "Warp" },
  { id: "items", title: "Items" },
  { id: "values", title: "Values" },
  { id: "tests", title: "Tests" },
];

/** Find anything: one search over places, items, names and setups. Enter
 * runs the highlighted result, Tab opens it in its tab, Esc closes. */
export function Palette() {
  const open = useDev((s) => s.palette);

  if (!open) return null;

  return <PaletteDialog />;
}

function PaletteDialog() {
  const can = useCanSend();

  const [query, setQuery] = useState("");

  const hits = useHits(query);

  const items = hits.map((hit, i) => ({
    ...hit,
    id: `${hit.tab}/${i}`,
    group: hit.tab,
    icon: icon(hit.tab),
    title: hit.label,
    muted: hit.sends && !can,
  }));

  return (
    <SharedPalette
      where="dev"
      label="Find anything"
      placeholder="Place, item, value or test"
      hint="Type to find a place, item, GameData name or test setup"
      query={query}
      onQuery={setQuery}
      groups={GROUPS}
      items={items}
      className="absolute inset-0 p-3"
      keys={KEYS}
      onClose={close}
      onRun={(hit) => {
        if (hit.muted) return;
        hit.run();
        close();
      }}
      onKey={(key, hit) => {
        if (key !== "Tab") return false;
        if (hit) {
          openWith(hit.tab, query);
          close();
        }
        return true;
      }}
    />
  );
}

const icon = (tab: DevTab): LucideIcon =>
  TABS.find((t) => t.id === tab)?.icon ?? Search;

/** The first `PER_GROUP` of `labels` holding every word of `query`, in
 * the label or the `text` it's found by. */
const top = (
  labels: string[],
  query: string,
  text?: (label: string) => string,
) => matching(labels, query, PER_GROUP, text);

/** Every result for `query`: places for Link's age, items, GameData names
 * and saved setups. */
function useHits(query: string): Hit[] {
  const places = useDev((s) => s.options.places);
  const items = useDev((s) => s.options.items);
  const names = useDev((s) => s.options.names);
  const child = useDev((s) => s.game.state?.child);
  const tests = useDev((s) => s.tests.names);

  return useMemo(() => {
    const spotByLabel = new Map(
      spots(places, child, "").map((s) => [title(s), s]),
    );
    const byEitherName = (label: string) => {
      const spot = spotByLabel.get(label);
      return spot ? searched(spot) : label;
    };
    return [
      ...top([...spotByLabel.keys()], query, byEitherName).map((label) => ({
        tab: "warp" as const,
        label,
        sends: true,
        run: () => {
          const spot = spotByLabel.get(label);
          if (spot) void warpTo(spot);
        },
      })),
      ...top(items, query).map((label) => ({
        tab: "items" as const,
        label,
        sends: true,
        run: () => void give(label, 1),
      })),
      ...top(names, query).map((label) => ({
        tab: "values" as const,
        label,
        sends: false,
        run: () => {
          useUi.setPath("dev.set.name", label);
          openTab("values");
        },
      })),
      ...top(tests ?? [], query).map((label) => ({
        tab: "tests" as const,
        label,
        sends: true,
        run: () => void apply(label),
      })),
    ];
  }, [places, items, names, child, tests, query]);
}

/** Opens `tab` with `query` in its search. */
function openWith(tab: Hit["tab"], query: string) {
  if (tab === "warp") useUi.setPath("dev.teleport.places", query);
  else if (tab === "values") useUi.setPath("dev.set.name", query);
  openTab(tab);
}

const close = () => useDev.setPath("palette", false);
