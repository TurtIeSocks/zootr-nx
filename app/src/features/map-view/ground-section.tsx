import { CheckboxField } from "@/components/toggle-field";
import { Segmented } from "@/components/ui/segmented";
import { CutSlider } from "@/features/map-view/cut-slider";
import { useThree } from "@/features/map-view/use-three";
import { useUi } from "@/stores/ui";

const LOOKED = [
  { id: "art", label: "Map art" },
  { id: "height", label: "Height" },
  { id: "slope", label: "Slope" },
] as const;

/** Each thing the ground can show, in order. */
const PARTS = [
  { part: "mapGroundLines", label: "Height lines" },
  { part: "mapGroundWater", label: "Water depth" },
  { part: "mapGroundUnseen", label: "Invisible walls" },
  { part: "mapGroundHills", label: "Hills outside" },
  { part: "mapGroundSkins", label: "Wall textures" },
] as const;

/** The Debug menu's part on the 3D map's ground (map in 3D spec, 2). */
export function GroundSection() {
  if (!useThree()) return null;

  return (
    <section aria-label="Ground" className="flex flex-col gap-2">
      <h3 className="font-medium text-xs">Ground</h3>
      <LookPicker />
      <ul className="grid grid-cols-2 gap-x-3 gap-y-2">
        {PARTS.map(({ part, label }) => (
          <li key={part}>
            <PartBox part={part} label={label} />
          </li>
        ))}
      </ul>
      <CutSlider />
    </section>
  );
}

/** What colors the ground. */
function LookPicker() {
  const look = useUi((s) => s.mapGroundLook);

  return (
    <Segmented
      full
      aria-label="Color the ground by"
      options={LOOKED}
      value={look}
      onValueChange={(to) => useUi.setPath("mapGroundLook", to)}
    />
  );
}

/** Props for {@link PartBox}. */
interface PartBoxProps {
  part: (typeof PARTS)[number]["part"];
  label: string;
}

/** Shows one part of the ground, or hides it. */
function PartBox({ part, label }: PartBoxProps) {
  const shown = useUi((s) => s[part]);

  return (
    <CheckboxField
      className="gap-1.5 text-xs"
      checked={shown}
      onChange={(on) => useUi.setPath(part, on)}
      label={label}
    />
  );
}
