import { HUE_GRADIENT } from "./color-picker.constants";
import { Strip } from "./strip";

export function HueStrip({
  h,
  onChange,
}: {
  h: number;
  onChange: (h: number) => void;
}) {
  return (
    <Strip
      slot="color-picker-hue"
      label="Hue"
      fraction={h / 360}
      max={360}
      valueText={(n) => `${n} degrees`}
      background={HUE_GRADIENT}
      onChange={(f) => onChange(f * 360)}
    />
  );
}
