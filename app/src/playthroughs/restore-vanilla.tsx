import { CircleOff } from "lucide-react";
import { useState } from "react";
import { BasicDialog, CancelFooter } from "@/components/dialogs";
import { Button } from "@/components/ui/button";
import { WhyButton } from "@/components/why-button";
import { CLOSE_GAME } from "@/lib/config";
import { uninstall, useSeeds } from "@/stores/seeds";

/** Takes the mod off every target, so the game plays as the base game.
 * Shown once a mod is installed, and waits while a game runs. Saves stay
 * as they are. It asks first. */
export function RestoreVanilla() {
  const installed = useSeeds((s) => s.history.installed !== null);
  const [busy] = useSeeds.usePath("busy");
  const [running] = useSeeds.usePath("running");
  const [asking, setAsking] = useState(false);
  if (!installed) return null;
  return (
    <>
      <WhyButton
        variant="secondary"
        why={running && CLOSE_GAME}
        tip="Take the mod off so the game plays vanilla"
        disabled={busy}
        onClick={() => setAsking(true)}
      >
        <CircleOff />
        Restore vanilla game
      </WhyButton>
      <BasicDialog
        open={asking}
        onClose={() => setAsking(false)}
        title="Restore the vanilla game?"
        description="The mod comes off every target, so the game plays as the base game."
      >
        <p className="text-[13px] text-ink-muted">
          Your saves stay as they are. Play a playthrough to put its seed back.
        </p>
        <CancelFooter>
          <Button
            disabled={busy}
            onClick={() => {
              setAsking(false);
              void uninstall();
            }}
          >
            Restore vanilla game
          </Button>
        </CancelFooter>
      </BasicDialog>
    </>
  );
}
