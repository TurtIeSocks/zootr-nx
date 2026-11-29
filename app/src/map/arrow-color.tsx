import { ColorPicker } from "@/components/ui/color-picker";
import { LINK_RED, useUi } from "@/stores/ui";

/** The colour of Link's arrow, for over the map below Follow. */
export function ArrowColor() {
  const [color, setColor] = useUi.usePath("linkArrow");
  return (
    <ColorPicker
      mode="hex"
      alpha={false}
      value={color}
      onChange={setColor}
      presets={[
        LINK_RED,
        "#ffd54f",
        "#4fc3f7",
        "#76ff03",
        "#ff4081",
        "#ffffff",
      ]}
      aria-label="Link's arrow colour"
      className="size-7 rounded-sm shadow-md"
    />
  );
}
