import { Eye } from "lucide-react";
import { Button } from "@/components/ui/button";
import { move, TITLES } from "@/lib/items/layout";
import { setSections, useItems } from "@/stores/items";

/** A Show button for each hidden section. */
export function Hidden() {
  const hidden = useItems((s) => s.hidden);

  if (hidden.length === 0) return null;

  return (
    <div className="mt-1 flex flex-wrap gap-1.5">
      {hidden.map((s) => (
        <Button
          key={s}
          size="sm"
          variant="secondary"
          className="rounded-full"
          aria-label={`Show ${TITLES[s]}`}
          onClick={() => {
            const next = move(
              useItems.getPath("options.sections"),
              s,
              "show",
              0,
            );
            if (next) setSections(next);
          }}
        >
          <Eye />
          {TITLES[s]}
        </Button>
      ))}
    </div>
  );
}
