import type { SetItem } from "@/bindings";
import { SHOWN } from "@/features/map-view/summed-shown";
import { useShell } from "@/stores/shell";

/** A set's items, each once with its copies. */
const itemsOf = (set: SetItem[]) =>
  set.map((i) => (i.count > 1 ? `${i.name} ×${i.count}` : i.name));

/** The item sets that get the check, cheapest first: the first few, or all
 * of them. Subscribes to whether all show. */
export function SummedSets({ sets }: { sets: SetItem[][] }) {
  const all = useShell((s) => s.pages?.summedUp?.all ?? false);

  return (
    <ol className="mt-1 list-decimal pl-5 text-xs">
      {(all ? sets : sets.slice(0, SHOWN)).map((set) => {
        const items = itemsOf(set);
        return (
          <li key={items.join(" ")} className="mt-0.5">
            {items.map((item) => (
              <span
                key={item}
                className="font-medium text-ink after:px-1.5 after:font-normal after:text-ink-faint after:content-['·'] last:after:content-none"
              >
                {item}
              </span>
            ))}
          </li>
        );
      })}
    </ol>
  );
}
