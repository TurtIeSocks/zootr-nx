import { Play, Square } from "lucide-react";
import { WhyButton } from "@/components/why-button";
import { begin, end, useMeasure, useRunning } from "@/stores/measure";

/** Starts a measurement where Link stands, then stops it where he stands
 * by then, and says how to stand. */
export function MeasureButton() {
  return (
    <div className="flex flex-col gap-1.5">
      <StartStop />
      <p className="text-ink-faint text-xs">
        It measures from Link's feet, so stand as close to each edge as you can
      </p>
    </div>
  );
}

/** The button itself, off with no game to read. */
function StartStop() {
  const gone = useMeasure((s) => s.live === null);

  const running = useRunning();

  return (
    <WhyButton
      size="lg"
      variant={running ? "destructive" : "default"}
      className="h-14 w-full text-base"
      why={gone && "Start the game first: this reads where Link stands"}
      onClick={running ? end : begin}
    >
      {running ? <Square /> : <Play />}
      {running ? "Stop" : "Start"}
    </WhyButton>
  );
}
