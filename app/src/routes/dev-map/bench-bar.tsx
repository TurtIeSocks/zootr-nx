import { Dices, Lock, LockOpen } from "lucide-react";
import { TipButton } from "@/components/tip-button";
import { Button } from "@/components/ui/button";
import { MOD } from "@/lib/platform";
import { BenchSeed } from "@/routes/dev-map/bench-seed";
import { InstallButton } from "@/routes/dev-map/install-button";
import { lock, redo, roll, useBench } from "@/stores/bench";

/** The tools along the Dev map's top edge: reshuffle, hold, install, the
 * note that the settings changed under a hold, and the seed in the corner. */
export function BenchBar() {
  return (
    <>
      <ReshuffleButton />
      <HoldButton />
      <InstallButton />
      <StaleNote />
      <BenchSeed />
    </>
  );
}

/** Rolls a new seed. It subscribes to whether a shuffle runs. */
function ReshuffleButton() {
  const shuffling = useBench((s) => s.shuffling);

  return (
    <TipButton
      label="Reshuffle"
      tip={shuffling ? "Shuffling…" : `Roll a new seed (${MOD}⇧R)`}
      disabled={shuffling}
      onClick={() => void roll()}
    >
      <Dices />
    </TipButton>
  );
}

/** Freezes the bench: a settings change then marks it stale and shuffles
 * nothing. It subscribes to the hold. */
function HoldButton() {
  const hold = useBench((s) => s.hold);

  return (
    <TipButton
      label="Hold"
      tip={
        hold
          ? "Held: a settings change only marks the bench stale. Click to let go"
          : "Hold this bench seed through settings changes"
      }
      pressed={hold}
      onClick={() => void lock(!hold)}
    >
      {hold ? <Lock /> : <LockOpen />}
    </TipButton>
  );
}

/** Says the settings changed under a held bench, and shuffles the seed held
 * again on a click. It subscribes to that. */
function StaleNote() {
  const stale = useBench((s) => s.stale);

  if (!stale) return null;

  return (
    <Button variant="soft" size="sm" onClick={() => void redo()}>
      Settings changed: reshuffle?
    </Button>
  );
}
