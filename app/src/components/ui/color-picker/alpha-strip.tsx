import { CHECKER_BG } from "./color-picker.constants";
import { Strip } from "./strip";

export function AlphaStrip({
  a,
  l,
  c,
  h,
  onChange,
}: {
  a: number;
  l: number;
  c: number;
  h: number;
  onChange: (next: number) => void;
}) {
  const color = `oklch(${l} ${c} ${h})`;

  return (
    <Strip
      slot="color-picker-alpha"
      label="Alpha"
      fraction={a}
      max={100}
      valueText={(n) => `${n}%`}
      background={`linear-gradient(to right, transparent, ${color}), ${CHECKER_BG}`}
      onChange={onChange}
    />
  );
}
