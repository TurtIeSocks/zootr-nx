import { ColorPicker } from "@/components/ui/color-picker";
import { PRESETS } from "@/lib/colors";
import { useSaveDraft } from "@/lib/use-save-config";
import { useConfig } from "@/stores/config";

const SWATCHES = PRESETS.map(([, hex]) => hex);

/** Props for {@link Swatch}. */
interface SwatchProps {
  hex: string;
  /** The slot's name, shown over it when the palette is split. */
  name?: string;
  label: string;
  onChange: (hex: string) => void;
}

/** One color: the picker with its presets and recent colors, and its
 * code. */
export function Swatch({ hex, name, label, onChange }: SwatchProps) {
  return (
    <div className="flex flex-col gap-0.5">
      {name && <span className="text-ink-muted text-xs">{name}</span>}
      <div className="flex w-32 items-center gap-2">
        <HexPicker hex={hex} label={label} onChange={onChange} />
        <code className="text-ink-muted text-xs">{hex}</code>
      </div>
    </div>
  );
}

/** The picker itself. Subscribes to the recent colors, and saves them when
 * they change. */
function HexPicker({ hex, label, onChange }: Omit<SwatchProps, "name">) {
  const recents = useConfig((s) => s.config.color_recents);

  const store = useSaveDraft();

  return (
    <ColorPicker
      mode="hex"
      alpha={false}
      value={hex}
      onChange={onChange}
      presets={SWATCHES}
      history={recents as `#${string}`[]}
      onHistoryChange={(h) => store({ color_recents: h })}
      aria-label={label}
    />
  );
}
