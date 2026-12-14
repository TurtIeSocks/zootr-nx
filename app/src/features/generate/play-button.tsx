import { Loader2, Play } from "lucide-react";
import type { RunRow } from "@/bindings";
import { WhyButton } from "@/components/why-button";
import { PlayDialogs } from "@/features/generate/play-dialogs";
import { usePlay, usePlayBlocked } from "@/features/generate/use-play";
import { useRequest } from "@/lib/request";
import { useSeeds } from "@/stores/seeds";
import { fix } from "@/stores/shell";

/** Props for {@link PlayButton}. */
interface PlayButtonProps {
  row: RunRow;
  /** What the button says. */
  label?: string;
}

/** Launches the run on its target. A ready run whose settings changed
 * since its seed asks first, and so does a game whose build lacks the
 * installed hook patch. Runs in the request around it, which tells it
 * apart from another job. */
export function PlayButton({ row, label = "Play" }: PlayButtonProps) {
  return (
    <>
      <PlayTrigger row={row} label={label} />
      <PlayDialogs row={row} owner="button" />
    </>
  );
}

/** The button itself, off while a seed is made, the launch runs or the target
 * can't start. Subscribes to those. */
function PlayTrigger({ row, label }: Required<PlayButtonProps>) {
  const seedsBusy = useSeeds((s) => s.busy);

  const click = usePlay(row, "button");
  const why = usePlayBlocked(row);

  const { busy } = useRequest();

  return (
    <WhyButton
      disabled={seedsBusy || busy}
      why={why}
      onWhy={() => fix(why)}
      onClick={click}
    >
      {busy ? <Loader2 className="animate-spin" /> : <Play />}
      {label}
    </WhyButton>
  );
}
