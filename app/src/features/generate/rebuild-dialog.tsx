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
        <PlayAnyway target={shown} accept={accept} onClick={then(onPlay)} />
        {build?.command && (
          <RebuildAndPlay target={shown} onClick={then(onRebuild)} />
        )}
      </CancelFooter>
    </BasicDialog>
  );
}

/** Props for the dialog's buttons. */
interface ButtonProps {
  /** The target the dialog is about. */
  target: string | undefined;
  onClick: () => void;
}

/** Plays with the build as it is, off while the target runs. Subscribes to
 * whether it does. */
function PlayAnyway({
  target,
  accept,
  onClick,
}: ButtonProps & { accept: boolean }) {
  const running = useTargetRunning(target);

  return (
    <WhyButton
      variant="secondary"
      why={running && target !== undefined && alreadyRunning(target)}
      onClick={onClick}
    >
      {accept ? "Play" : "Play Anyway"}
    </WhyButton>
  );
}

/** Rebuilds the target, then plays, off while it runs. Subscribes to whether
 * it does. */
function RebuildAndPlay({ target, onClick }: ButtonProps) {
  const running = useTargetRunning(target);

  return (
    <WhyButton why={running && `Close ${target} first`} onClick={onClick}>
      Rebuild and Play
    </WhyButton>
  );
}
