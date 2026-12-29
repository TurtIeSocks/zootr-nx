import { useState } from "react";
import { commands } from "@/bindings";
import { InlineError } from "@/components/callout";
import { Loading } from "@/components/load-gate";
import { type EdgeMark, ScrollEdges } from "@/components/scroll-edges";
import { call } from "@/lib/api";
import type { SpoilerTab } from "@/lib/spoiler/rows";
import { useLoad } from "@/lib/use-load";
import { ChecksTab } from "@/routes/spoiler/checks-tab";
import { Detail } from "@/routes/spoiler/detail";
import { DogsTab } from "@/routes/spoiler/dogs-tab";
import { EntrancesTab } from "@/routes/spoiler/entrances-tab";
import { HeroTab } from "@/routes/spoiler/hero-tab";
import { SpheresTab } from "@/routes/spoiler/spheres-tab";
import { SpoilerContext, useShownTab } from "@/routes/spoiler/spoiler-context";
import { TabBar } from "@/routes/spoiler/tab-bar";

/** Props for {@link SpoilerBody}. */
interface SpoilerBodyProps {
  /** The seed's history id. */
  id: number;
}

/** A seed's spoiler: the rounds a playthrough collects things in, the Way
 * of the Hero, and every check with its rule. Loads it, then shows it with
 * its pick in context, edge to edge in whatever frame holds it. Key it by
 * `id`, so another seed starts a fresh load and pick. */
export function SpoilerBody({ id }: SpoilerBodyProps) {
  const loaded = useLoad(loadSpoiler, id);

  const [picked, pick] = useState<string>();

  if (loaded.status === "loading") return <Loading />;

  if (loaded.status === "error")
    return <InlineError error={loaded.error} className="px-5 py-3" />;

  return (
    <SpoilerContext value={{ spoiler: loaded.data, picked, pick }}>
      <div className="border-line border-b px-5 py-2.5">
        <TabBar />
      </div>
      <ScrollEdges marks={GLOW_MARKS}>
        <TabPanel />
      </ScrollEdges>
      <Detail />
    </SpoilerContext>
  );
}

/** The shown tab's body. */
function TabPanel() {
  const Panel = PANELS[useShownTab()];

  return <Panel />;
}

/** The tab bodies by tab. */
const PANELS: Record<SpoilerTab, () => React.JSX.Element> = {
  spheres: SpheresTab,
  hero: HeroTab,
  checks: ChecksTab,
  entrances: EntrancesTab,
  dogs: DogsTab,
};

/** Glowing cards scrolled out of view, as dots on the scroll edges. */
const GLOW_MARKS: EdgeMark[] = [
  {
    selector: "[data-glow=all],[data-glow=any]",
    label: "needed",
    className: "bg-gold",
  },
  {
    selector: "[data-glow=unlocked]",
    label: "unlocked",
    className: "bg-info-ink",
  },
];

/** Loads a seed's spoiler by its history id. */
const loadSpoiler = (id: number) => call(commands.spoiler(id));
