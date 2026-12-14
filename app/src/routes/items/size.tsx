import type { IconSize } from "@/bindings";
import { Segmented } from "@/components/ui/segmented";
import { useItems } from "@/stores/items";
import { set } from "./set";

/** The tile sizes, as the size picker's options. */
const SIZES: { id: IconSize; label: string }[] = (
  ["Small", "Medium", "Large"] as const
).map((s) => ({ id: s, label: s }));

/** The tile size. */
export function Size() {
  const size = useItems((s) => s.options.size);

  return (
    <Segmented
      full
      aria-label="Size"
      options={SIZES}
      value={size}
      onValueChange={(size) => set({ size })}
    />
  );
}
