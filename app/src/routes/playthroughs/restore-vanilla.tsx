import { CircleOff } from "lucide-react";
import { useEffect } from "react";
import { BasicDialog, CancelFooter } from "@/components/dialogs";
import { Button } from "@/components/ui/button";
import { WhyButton } from "@/components/why-button";
import { CLOSE_GAME } from "@/lib/config";
import { uninstall, useSeeds } from "@/stores/seeds";
import { useShell } from "@/stores/shell";

/** Takes the mod off every target, so the game plays as the base game.
 * Shown once a mod is installed, and waits while a game runs. Saves stay
 * as they are. It asks first. */
export function RestoreVanilla() {
  const installed = useSeeds((s) => s.history.installed !== null);

  // The question closes with the button.
  useEffect(
    () => () => useShell.setPath("play.playthroughs.restoring", undefined),
    [],
  );

  if (!installed) return null;

  return (
    <>
      <RestoreButton
        onClick={() => useShell.setPath("play.playthroughs.restoring", true)}
      />
      <RestoreQuestion />
    </>
  );
}

/** The question asked first. Subscribes to whether it's open. */
function RestoreQuestion() {
  const asking = useShell((s) => s.play?.playthroughs?.restoring ?? false);

  const close = () => useShell.setPath("play.playthroughs.restoring", false);

  return (
    <BasicDialog
      open={asking}
      onClose={close}
      title="Restore the vanilla game?"
      description="The mod comes off every target, so the game plays as the base game."
    >
      <p className="text-[13px] text-ink-muted">
        Your saves stay as they are. Play a playthrough to put its seed back.
      </p>
      <CancelFooter>
        <ConfirmRestore
          onConfirm={() => {
            close();
            void uninstall();
          }}
        />
      </CancelFooter>
    </BasicDialog>
  );
}

/** Props for {@link RestoreButton}. */
interface RestoreButtonProps {
  onClick: () => void;
}

/** Opens the question. Subscribes to whether a game runs and to the busy
 * flag. */
function RestoreButton({ onClick }: RestoreButtonProps) {
  const busy = useSeeds((s) => s.busy);
  const running = useSeeds((s) => s.running);

  return (
    <WhyButton
      variant="secondary"
      why={running && CLOSE_GAME}
      tip="Take the mod off so the game plays vanilla"
      disabled={busy}
      onClick={onClick}
    >
      <CircleOff />
      Restore vanilla game
    </WhyButton>
  );
}

/** Props for {@link ConfirmRestore}. */
interface ConfirmRestoreProps {
  onConfirm: () => void;
}

/** The question's yes. Subscribes to the busy flag. */
function ConfirmRestore({ onConfirm }: ConfirmRestoreProps) {
  const busy = useSeeds((s) => s.busy);

  return (
    <Button disabled={busy} onClick={onConfirm}>
      Restore vanilla game
    </Button>
  );
}
