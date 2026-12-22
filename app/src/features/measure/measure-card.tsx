import { useEffect } from "react";
import { AbilityList } from "@/features/measure/ability-list";
import { MeasureButton } from "@/features/measure/measure-button";
import { Readings } from "@/features/measure/readings";
import { init, useMeasure } from "@/stores/measure";

/** The measuring tool: Start and Stop where Link stands, how far that is,
 * and which of his abilities cross it. Where Link is comes from whoever
 * shows it, through the store's `feed`. */
export function MeasureCard() {
  useEffect(() => {
    init().catch((e) => useMeasure.setPath("error", String(e)));
  }, []);

  return (
    <div className="flex flex-col gap-2.5">
      <section
        aria-label="Distance"
        className="flex flex-col gap-3 rounded-lg border border-line bg-surface p-3 shadow-xs"
      >
        <MeasureButton />
        <MeasureError />
        <Readings />
      </section>
      <AbilityList />
    </div>
  );
}

/** Why the last press was refused. */
function MeasureError() {
  const error = useMeasure((s) => s.error);

  if (!error) return null;

  return (
    <p role="alert" className="text-[13px] text-danger-ink">
      {error}
    </p>
  );
}
