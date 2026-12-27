import { SwitchField } from "@/components/toggle-field";
import { Segmented } from "@/components/ui/segmented";
import { Slider } from "@/components/ui/slider";
import { REACH, setPaint } from "@/features/map-view/paint-tool";
import { useShell } from "@/stores/shell";

const TOOLS = [
  { id: "bucket", label: "Bucket" },
  { id: "brush", label: "Brush" },
] as const;

/** What the paint does. */
export function PaintOptions() {
  return (
    <>
      <Tool />
      <Brush />
      <Length
        of="step"
        label="Crosses steps up to"
        min={0.1}
        max={3}
        step={0.1}
      />
      <Choice of="shore" label="Bucket stops at the water's edge" />
      <Choice of="apart" label="Stays out of other zones" />
    </>
  );
}

/** Picks the bucket or the brush. */
function Tool() {
  const tool = useShell((s) => s.pages?.paint?.tool);

  return (
    <Segmented
      full
      aria-label="Tool"
      options={TOOLS}
      value={tool}
      onValueChange={(tool) => setPaint({ tool })}
    />
  );
}

/** How to use the tool picked, and the brush's reach while it's the brush. */
function Brush() {
  const on = useShell((s) => s.pages?.paint?.tool === "brush");

  if (!on)
    return (
      <p className="text-ink-faint text-xs">Click the ground to fill it</p>
    );

  return (
    <>
      <p className="text-ink-faint text-xs">
        Drag to paint, ⌥ drag to erase, right-drag to turn
      </p>
      <Length of="size" label="Brush" {...REACH} />
    </>
  );
}

/** Props for {@link Choice}. */
interface ChoiceProps {
  /** Which of the paint's choices it is. */
  of: "shore" | "apart";
  label: string;
}

/** Turns one thing that stops paint on or off. */
function Choice({ of, label }: ChoiceProps) {
  const on = useShell((s) => s.pages?.paint?.[of]) ?? false;

  return (
    <SwitchField
      id={`paint-${of}`}
      label={label}
      checked={on}
      onChange={(on) => setPaint({ [of]: on })}
    />
  );
}

/** Props for {@link Length}. */
interface LengthProps {
  /** Which of the paint's lengths it is. */
  of: "size" | "step";
  label: string;
  min: number;
  max: number;
  step: number;
}

/** One of the paint's lengths picked on a slider, in m. */
function Length({ of, label, ...range }: LengthProps) {
  return (
    <div className="flex items-center gap-2 text-xs">
      <span className="shrink-0">{label}</span>
      <LengthSlider of={of} label={label} {...range} />
      <LengthSaid of={of} />
    </div>
  );
}

const useLength = (of: LengthProps["of"]) =>
  useShell((s) => s.pages?.paint?.[of]) ?? 0;

function LengthSlider({ of, label, ...range }: LengthProps) {
  const value = useLength(of);

  return (
    <Slider
      aria-label={label}
      {...range}
      value={[value]}
      onValueChange={([to = value]) => setPaint({ [of]: to })}
    />
  );
}

function LengthSaid({ of }: Pick<LengthProps, "of">) {
  const value = useLength(of);

  return (
    <span className="w-10 shrink-0 text-right tabular-nums">
      {value.toFixed(1)} m
    </span>
  );
}
