import { Check } from "lucide-react";
import { Tip } from "@/components/tip";
import { DogSoul } from "@/features/tracker/dog-soul";
import { DogSwatch } from "@/features/tracker/dog-swatch";
import { cn } from "@/lib/utils";
import { useItems } from "@/stores/items";

/** Props for {@link DogRow}. */
interface DogRowProps {
  name: string;
}

/** One dog, on its own coat and face colors, whether Link holds its soul
 * where they're shuffled, and the area he found it in once he has. */
export function DogRow({ name }: DogRowProps) {
  const found = useItems((s) => s.dogs[name]?.found);

  return (
    <li className={cn("flex items-center gap-1.5", !found && "opacity-75")}>
      <DogSwatch name={name} />
      <span className="shrink-0">{name}</span>
      <DogSoul name={name} />
      {found && (
        <>
          <Check aria-label="Found" className="size-3 shrink-0" />
          <Tip tip={found}>
            <span className="truncate opacity-75">{found}</span>
          </Tip>
        </>
      )}
    </li>
  );
}
