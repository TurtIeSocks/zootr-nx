import { Segmented } from "@/components/ui/segmented";
import { AbilityRow } from "@/features/measure/ability-row";
import { type Age, useAge, useMeasure } from "@/stores/measure";

const AGES: { id: Age; label: string }[] = [
  { id: "child", label: "Child" },
  { id: "adult", label: "Adult" },
];

/** What each of Link's abilities reaches at one age, and what it makes of
 * the measurement. */
export function AbilityList() {
  // Both ages list the same abilities, in the same order.
  const rows = useMeasure((s) => s.rows?.child);

  if (!rows) return null;

  return (
    <section
      aria-label="Abilities"
      className="rounded-lg border border-line bg-surface shadow-xs"
    >
      <div className="flex items-center justify-between gap-2 px-3 pt-3 pb-2">
        <h2 className="font-semibold text-[13.5px]">What crosses it</h2>
        <AgePicker />
      </div>
      <ul className="divide-y divide-line border-line border-y">
        {rows.map((row, i) => (
          <AbilityRow key={row.id} at={i} />
        ))}
      </ul>
      <p className="px-3 py-2 text-ink-faint text-xs">
        By distance alone: walls, ceilings and anything else in the way aren't
        checked
      </p>
    </section>
  );
}

/** Link's age for the list: his own until another is picked. */
function AgePicker() {
  const age = useAge();

  return (
    <Segmented
      aria-label="Age"
      options={AGES}
      value={age}
      onValueChange={(id) => useMeasure.setPath("age", id)}
    />
  );
}
