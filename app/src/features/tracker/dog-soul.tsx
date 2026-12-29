import { Ghost } from "lucide-react";
import { Tip } from "@/components/tip";
import { cn } from "@/lib/utils";
import { useItems } from "@/stores/items";

/** Props for {@link DogSoul}. */
interface DogSoulProps {
  name: string;
}

/** Whether Link holds one dog's soul. A seed that doesn't shuffle them draws
 * nothing. */
export function DogSoul({ name }: DogSoulProps) {
  const soul = useItems((s) => s.dogs[name]?.soul);

  if (soul == null) return null;

  const says = soul ? "Has its soul" : "Needs its soul";

  return (
    <Tip tip={says}>
      <Ghost
        aria-label={says}
        className={cn("size-3 shrink-0", !soul && "opacity-30")}
      />
    </Tip>
  );
}
