import type { Build } from "@/bindings";
import { BasicDialog, CancelFooter } from "@/components/dialogs";
import { WhyButton } from "@/components/why-button";
import { useKept } from "@/features/generate/use-kept";
import { errorParts } from "@/lib/api";
import { alreadyRunning } from "@/lib/config";
import { useTargetRunning } from "@/stores/seeds";

/** Props for {@link RebuildDialog}. */
interface RebuildDialogProps {
  /** The target about to start; the dialog is open while it's set. */
  name: string | undefined;
  build: Build | null | undefined;
  onClose: () => void;
  onRebuild: () => void;
  onPlay: () => void;
}

/** Asked before Play starts a game whose build has another hook patch
 * than the installed one: Rebuild (then play), Play Anyway, or Cancel.
 * A game that holds the patch until it's accepted is asked about that
 * instead: it has to start for the player to accept it. */
export function RebuildDialog({
  name,
  build,
  onClose,
  onRebuild,
  onPlay,
}: RebuildDialogProps) {
  // The dialog keeps the name, and so its buttons' state, while it fades
  // out.
  const shown = useKept(name);
  const running = useTargetRunning(shown);
  const then = (f: () => void) => () => {
    onClose();
    f();
  };
  const text = build?.text ? errorParts(build.text) : undefined;
  const accept = build?.status.kind === "unaccepted";
  return (
    <BasicDialog
      open={name !== undefined}
      onClose={onClose}
      title={accept ? `Accept zootr in ${shown}?` : `Rebuild ${shown} first?`}
      description={
        accept ? (
          <>
            {text && <>{text.said}. </>}
            {text?.details}
          </>
        ) : (
          <>
            {text && <>{text.said}. </>}
            {build?.command
              ? "Until it's rebuilt, some of the randomizer's changes may not work."
              : "Until it's rebuilt by hand, some of the randomizer's changes may not work."}
          </>
        )
      }
    >
      <CancelFooter>
        <WhyButton
          variant="secondary"
          why={running && shown !== undefined && alreadyRunning(shown)}
          onClick={then(onPlay)}
        >
          {accept ? "Play" : "Play Anyway"}
        </WhyButton>
        {build?.command && (
          <WhyButton
            why={running && `Close ${shown} first`}
            onClick={then(onRebuild)}
          >
            Rebuild and Play
          </WhyButton>
        )}
      </CancelFooter>
    </BasicDialog>
  );
}
