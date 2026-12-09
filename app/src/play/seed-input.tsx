import { Dices } from "lucide-react";
import { TipButton } from "@/components/tip-button";
import { Input } from "@/components/ui/input";
import { digits } from "@/play/generate";
import { useUi } from "@/stores/ui";

/** The seed to generate with, blank to roll one, with Roll at its trailing
 * edge. */
export function SeedInput() {
  const [seed, setSeed] = useUi.usePath("newSeed.seed");
  return (
    <div className="relative w-[240px] max-w-full">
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
