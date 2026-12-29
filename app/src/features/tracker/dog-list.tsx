import { DogRow } from "@/features/tracker/dog-row";
import { useInk } from "@/features/tracker/use-ink";
import { cn } from "@/lib/utils";
import { useItems } from "@/stores/items";

/** The seed's dogs above the grid, under the goals: how many Link has
 * found, then a row for each. A seed that leaves them alone draws nothing. */
export function DogList() {
  const dogs = useItems((s) => s.dogs);

  const ink = useInk();

  const lines = Object.values(dogs);

  if (lines.length === 0) return null;

  return (
    <div
      className={cn(
        "w-0 min-w-full rounded-md border border-current/20 px-2.5 py-1.5 text-xs",
        ink,
      )}
    >
      <p className="flex items-baseline gap-x-2">
        <span className="font-semibold">Dogs</span>
        <span className="tabular-nums opacity-75">
          {lines.filter((d) => d.found).length}/{lines.length}
        </span>
      </p>
      <ul className="mt-1 grid grid-cols-[repeat(auto-fill,minmax(11rem,1fr))] gap-x-4 gap-y-0.5">
        {lines.map((d) => (
          <DogRow key={d.name} name={d.name} />
        ))}
      </ul>
    </div>
  );
}
