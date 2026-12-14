import { doorName } from "@/lib/spoiler/rows";
import { useSpoiler } from "@/routes/spoiler/spoiler-context";

/** Each shuffled way and where it leads in this seed. */
export function EntrancesTab() {
  const { spoiler } = useSpoiler();

  return (
    <ul aria-label="Entrances" className="flex flex-col px-5 py-4">
      {spoiler.entrances.map((d) => (
        <li
          key={d.id}
          className="flex h-8.5 items-center gap-2 px-2 text-[13px]"
        >
          <span className="w-80 text-ink-muted">{doorName(d)}</span>
          <span className="flex-1 font-medium">{d.dungeon_name}</span>
        </li>
      ))}
    </ul>
  );
}
