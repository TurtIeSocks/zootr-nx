import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { KEEP } from "@/features/map-view/selection-card/keep";
import { useMovableParts } from "@/features/map-view/selection-card/use-movable-parts";

/** Props for {@link PartPicker}. */
interface PartPickerProps {
  /** The part picked, or {@link KEEP}. */
  value: string;
  onChange: (part: string) => void;
}

/** Picks a part to move the selected checks to, when they can move. */
export function PartPicker({ value, onChange }: PartPickerProps) {
  const parts = useMovableParts();

  if (parts.length === 0) return null;

  return (
    <Select value={value} onValueChange={onChange}>
      <SelectTrigger aria-label="Part to move them to" className="h-7 text-xs">
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        <SelectItem value={KEEP}>Keep each one's part</SelectItem>
        {parts.map((p) => (
          <SelectItem key={p.key} value={p.key}>
            Move to part {p.label}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}
