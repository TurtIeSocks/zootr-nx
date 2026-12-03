import { Button } from "@/components/ui/button";

/** The colors a stream keys out, one click each. */
const KEY_COLORS = [
  { label: "Magenta", color: "#ff00ff" },
  { label: "Green", color: "#00ff00" },
] as const;

/** Props for {@link KeyColors}. */
interface KeyColorsProps {
  /** A key color was clicked. */
  onPick: (color: string) => void;
}

/** The shortcuts under a background picker: the two colors a stream is
 * likeliest to key out. */
export function KeyColors({ onPick }: KeyColorsProps) {
  return (
    <div className="flex items-center gap-1">
      {KEY_COLORS.map(({ label, color }) => (
        <Button
          key={color}
          size="sm"
          variant="ghost"
          onClick={() => onPick(color)}
        >
          <span
            aria-hidden
            className="size-3 rounded-sm border border-line-strong"
            style={{ background: color }}
          />
          {label}
        </Button>
      ))}
    </div>
  );
}
