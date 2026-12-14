import { Star } from "lucide-react";
import { Button } from "@/components/ui/button";
import { type Kind, PickRow } from "@/routes/dev/shared/stars";
import { useStars } from "@/routes/dev/stars";

/** The starred names of `kind`, each filling its field with a click. */
export function StarredNames({
  kind,
  onPick,
}: {
  kind: Kind;
  onPick: (name: string) => void;
}) {
  const { list } = useStars(kind);

  if (list.length === 0) return null;

  return (
    <PickRow
      title={
        <>
          <Star className="size-3 fill-gold text-gold" /> Starred
        </>
      }
    >
      {list.map((name) => (
        <Button
          key={name}
          size="sm"
          variant="secondary"
          aria-label={`Fill ${name}`}
          onClick={() => onPick(name)}
        >
          {name}
        </Button>
      ))}
    </PickRow>
  );
}
