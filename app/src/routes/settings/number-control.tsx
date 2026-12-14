import { useEffect, useState } from "react";
import type { SettingDef } from "@/bindings";
import { Input } from "@/components/ui/input";
import { Slider } from "@/components/ui/slider";
import { controlId, labelId } from "@/lib/setting";

/** Props for {@link NumberControl}. */
interface NumberControlProps {
  def: SettingDef;
  kind: Extract<SettingDef["kind"], { type: "number" }>;
  value: number;
  disabled: boolean;
  onCommit: (value: number) => void;
}

/** `value` on the steps of `kind`, inside its range. */
const onStep = (
  value: number,
  { min, max, step }: NumberControlProps["kind"],
) =>
  Math.min(max, Math.max(min, min + Math.round((value - min) / step) * step));

/** A number setting's slider and box. Both show the value while it moves,
 * and save it once: when the slider is let go, or the box is left or
 * Enter pressed. A typed value lands on the nearest step. */
export function NumberControl({
  def,
  kind,
  value,
  disabled,
  onCommit,
}: NumberControlProps) {
  // biome-ignore lint/plugin: the slider and the box each write it and the other follows, siblings under this one
  const [moving, setMoving] = useState(value);
  // biome-ignore lint/plugin: the box and the slider each write it and the other follows, siblings under this one
  const [typed, setTyped] = useState(String(value));

  const commit = (n: number) => {
    const next = onStep(n, kind);
    setMoving(next);
    setTyped(String(next));
    if (next !== value) onCommit(next);
  };

  useEffect(() => {
    setMoving(value);
    setTyped(String(value));
  }, [value]);

  return (
    <div className="flex w-56 items-center gap-3">
      <Slider
        aria-labelledby={labelId(def)}
        min={kind.min}
        max={kind.max}
        step={kind.step}
        value={[moving]}
        disabled={disabled}
        onValueChange={([n = value]) => {
          setMoving(n);
          setTyped(String(n));
        }}
        onValueCommit={([n = value]) => commit(n)}
      />
      <Input
        id={controlId(def)}
        type="number"
        aria-labelledby={labelId(def)}
        boxClassName="w-20 shrink-0"
        min={kind.min}
        max={kind.max}
        step={kind.step}
        value={typed}
        disabled={disabled}
        onChange={(e) => setTyped(e.target.value)}
        onBlur={() => {
          const n = Number(typed);
          if (typed.trim() === "" || Number.isNaN(n)) setTyped(String(value));
          else commit(n);
        }}
        onKeyDown={(e) => {
          if (e.key === "Enter") e.currentTarget.blur();
        }}
      />
    </div>
  );
}
