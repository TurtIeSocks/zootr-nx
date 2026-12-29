import { Dog } from "lucide-react";
import { isLight } from "@/lib/colors";
import { cn } from "@/lib/utils";
import { useItems } from "@/stores/items";

/** Props for {@link DogSwatch}. */
interface DogSwatchProps {
  /** The dog's name. */
  name: string;
}

/** A dog in its coat, edged in the color of its face. */
export function DogSwatch({ name }: DogSwatchProps) {
  const coat = useItems((s) => s.dogs[name]?.coat) ?? "";
  const face = useItems((s) => s.dogs[name]?.face);

  return (
    <span
      className={cn(
        "grid size-5 shrink-0 place-items-center rounded-full border-3",
        isLight(coat) ? "text-neutral-900" : "text-white",
      )}
      style={{ background: coat, borderColor: face }}
    >
      <Dog aria-hidden className="size-3" />
    </span>
  );
}
