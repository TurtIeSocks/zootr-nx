import { CircleAlert, Dices } from "lucide-react";
import type { RunRow } from "@/bindings";
import { Callout } from "@/components/callout";
import { CardHeader } from "@/components/card";
import { FixLink } from "@/components/fix-link";
import { TipButton } from "@/components/tip-button";
import { Input } from "@/components/ui/input";
import { BuildOverview } from "@/play/build-overview";
import { digits, generateKey } from "@/play/generate";
import { GenerateButton } from "@/play/generate-button";
import { GenerateSteps } from "@/play/generate-steps";
import { useSeeds } from "@/stores/seeds";
import { useUi } from "@/stores/ui";

/** The Build folder: makes the run's seed from its draft, and shows what
 * it builds with. */
export function BuildTab({ row }: { row: RunRow }) {
  return (
    <>
      <CardHeader
        title="New Seed"
        help="seed"
        description="Built from this playthrough's settings, and installed on its target"
      />
      {/* ⌘↵ works from anywhere in the folder. */}
      {/* biome-ignore lint/a11y/noStaticElementInteractions: keys bubble up from its controls */}
      <div
        className="flex flex-col gap-3 px-4 pt-2 pb-4"
        onKeyDown={generateKey}
      >
        <div className="flex flex-wrap items-center gap-2">
          <SeedInput />
          <div className="ml-auto">
            <GenerateButton row={row} again={row.state === "ready"} />
          </div>
        </div>
        <GenerateSteps />
        <BuildOverview row={row} />
        <Blocked />
      </div>
    </>
  );
}

/** The seed to generate with, blank to roll one, with Roll at its trailing
 * edge. */
function SeedInput() {
  const [seed, setSeed] = useUi.usePath("newSeed.seed");
  return (
    <div className="relative w-[280px] max-w-full">
      <Input
        clearable={false}
        className="h-10 pr-10 font-mono text-[15px]"
        placeholder="Random"
        aria-label="Seed"
        value={digits(seed)}
        onChange={(e) => setSeed(digits(e.target.value))}
      />
      <RollButton />
    </div>
  );
}

/** Rolls a random seed into the input. */
function RollButton() {
  return (
    <TipButton
      label="Roll a seed"
      tip="Roll a seed"
      variant="ghost"
      className="-translate-y-1/2 absolute top-1/2 right-1.5"
      onClick={() =>
        useUi.setPath(
          "newSeed.seed",
          String(Math.floor(Math.random() * Number.MAX_SAFE_INTEGER)),
        )
      }
    >
      <Dices />
    </TipButton>
  );
}

/** Why nothing can be installed, while no job runs. */
function Blocked() {
  const [blocked] = useSeeds.usePath("blocked");
  const [busy] = useSeeds.usePath("busy");
  if (!blocked || busy) return null;
  return (
    <Callout tone="gold" icon={CircleAlert}>
      <FixLink why={blocked} />
    </Callout>
  );
}
