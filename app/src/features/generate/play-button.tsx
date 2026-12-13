import { Loader2, Play } from "lucide-react";
import type { RunRow } from "@/bindings";
import { WhyButton } from "@/components/why-button";
import { usePlay } from "@/features/generate/use-play";
import { useRequest } from "@/lib/request";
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
  const play = usePlay(row, useRequest());
  return (
    <>
      <WhyButton
        disabled={play.disabled}
        why={play.why}
        onWhy={() => fix(play.why)}
        onClick={play.click}
      >
        {play.busy ? <Loader2 className="animate-spin" /> : <Play />}
        {label}
      </WhyButton>
      {play.dialogs}
    </>
  );
}
