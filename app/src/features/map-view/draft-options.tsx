import { Button } from "@/components/ui/button";
import { Slider } from "@/components/ui/slider";
import { draftsShown, joinDrafts } from "@/features/map-view/drafts";
import { setPaint } from "@/features/map-view/paint-tool";
import { useShell } from "@/stores/shell";

/** Which drafts are shown, and what's done with them. */
export function DraftOptions() {
  return (
    <>
      <div className="flex items-center gap-2 text-xs">
        <span className="shrink-0">Leaves out under</span>
        <LeastSlider />
        <LeastSaid />
      </div>
      <div className="flex items-center gap-2">
        <Count />
        <Picked label="Join" run={() => joinDrafts()} />
        <Picked label="Drop" run={() => joinDrafts(true)} />
        <SaveAll />
      </div>
    </>
  );
}

const useLeast = () => useShell((s) => s.pages?.paint?.least) ?? 0;

function LeastSlider() {
  const least = useLeast();

  return (
    <Slider
      aria-label="Leaves out under"
      min={2}
      max={200}
      step={2}
      value={[least]}
      onValueChange={([to = least]) => setPaint({ least: to })}
    />
  );
}

function LeastSaid() {
  const least = useLeast();

  return (
    <span className="w-14 shrink-0 text-right tabular-nums">{least} m²</span>
  );
}

const useCount = () =>
  useShell((s) => {
    const paint = s.pages?.paint;
    return paint?.drafts && draftsShown(paint).length;
  });

/** How many are shown. */
function Count() {
  const count = useCount();

  return (
    <span className="mr-auto tabular-nums">
      {count === undefined ? "Drafting…" : `${count} drafts`}
    </span>
  );
}

/** Props for {@link Picked}. */
interface PickedProps {
  label: string;
  run: () => void;
}

/** A button for the drafts picked. */
function Picked({ label, run }: PickedProps) {
  const none = useShell((s) => !s.pages?.paint?.painted.size);

  return (
    <Button size="sm" variant="secondary" disabled={none} onClick={run}>
      {label}
    </Button>
  );
}

/** Saves every draft shown as a zone. */
function SaveAll() {
  const busy = useShell((s) => s.pages?.paint?.savingAll) ?? false;

  const count = useCount();

  return (
    <Button
      size="sm"
      disabled={busy || !count}
      onClick={() => setPaint({ savingAll: true })}
    >
      {busy ? "Saving…" : "Save all"}
    </Button>
  );
}
