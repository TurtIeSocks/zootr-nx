import { SwitchField } from "@/components/toggle-field";
import { Slider } from "@/components/ui/slider";
import { DraftOptions } from "@/features/map-view/draft-options";
import { GapOptions } from "@/features/map-view/gap-options";
import { pickPaint, REACH } from "@/features/map-view/paint-tool";
import type { PaintTool } from "@/stores/moments-pages";
import { useShell } from "@/stores/shell";

/** How the tool out is used, and what stops it. */
export function PaintOptions() {
  const tool = useShell((s) => s.pages?.paint?.tool);

  if (tool === "eraser")
    return (
      <>
        <How />
        <Reach />
      </>
    );

  if (tool === "gaps")
    return (
      <>
        <How />
        <Length of="wide" label="Closes gaps up to" min={1} max={10} step={1} />
        <Filled />
        <GapOptions />
      </>
    );

  return (
    <>
      <How />
      {tool === "brush" && <Reach />}
      <Length
        of="step"
        label="Crosses steps up to"
        min={0.1}
        max={3}
        step={0.1}
      />
      {tool !== "brush" && (
        <Choice
          of="shore"
          label={
            tool === "auto"
              ? "Splits where Link starts to swim"
              : "Stops at the water's edge"
          }
        />
      )}
      <Choice of="apart" label="Stays out of other zones" />
      {tool === "auto" && (
        <>
          <Filled />
          <Length
            of="jumps"
            label="How far Link jumps"
            min={50}
            max={100}
            step={5}
            unit="%"
          />
          <Choice of="full" label="Leaves out ground with nothing on it" />
          <DraftOptions />
        </>
      )}
    </>
  );
}

/** How far the brush or the eraser reaches. */
function Reach() {
  return <Length of="size" label="Size" {...REACH} />;
}

/** How big a hole in a zone may be and be filled. */
function Filled() {
  return (
    <Length
      of="fill"
      label="Fills holes under"
      min={0}
      max={50}
      step={1}
      unit="m²"
    />
  );
}

/** What a click or a drag does. */
function How() {
  const tool = useShell((s) => s.pages?.paint?.tool) ?? "bucket";

  return <p className="text-ink-faint text-xs">{HOW[tool]}</p>;
}

const HOW: Record<PaintTool, string> = {
  auto: "Press Draft, then click drafts to join or drop them",
  gaps: "The colors are the ground each zone would take",
  bucket: "Click the ground to fill it",
  brush: "Drag to paint, right-drag to turn",
  eraser: "Drag over paint to rub it off, right-drag to turn",
};

/** Props for {@link Choice}. */
interface ChoiceProps {
  /** Which of the paint's choices it is. */
  of: "shore" | "apart" | "full";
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
      onChange={(on) => pickPaint({ [of]: on })}
    />
  );
}

/** Props for {@link Length}. */
interface LengthProps {
  /** Which of the paint's lengths it is. */
  of: "size" | "step" | "wide" | "fill" | "jumps";
  label: string;
  min: number;
  max: number;
  step: number;
  unit?: string;
}

/** One of the paint's lengths picked on a slider, in m, or a size in m², or
 * a share in %. */
function Length({ of, label, unit = "m", ...range }: LengthProps) {
  return (
    <div className="flex items-center gap-2 text-xs">
      <span className="shrink-0">{label}</span>
      <LengthSlider of={of} label={label} {...range} />
      <LengthSaid of={of} unit={unit} />
    </div>
  );
}

const useLength = (of: LengthProps["of"]) =>
  useShell((s) => s.pages?.paint?.[of]) ?? 0;

function LengthSlider({ of, label, ...range }: Omit<LengthProps, "unit">) {
  const value = useLength(of);

  return (
    <Slider
      aria-label={label}
      {...range}
      value={[value]}
      onValueChange={([to = value]) => pickPaint({ [of]: to })}
    />
  );
}

function LengthSaid({ of, unit }: Pick<LengthProps, "of" | "unit">) {
  const value = useLength(of);

  return (
    <span className="w-10 shrink-0 text-right tabular-nums">
      {unit === "m" ? value.toFixed(1) : value} {unit}
    </span>
  );
}
