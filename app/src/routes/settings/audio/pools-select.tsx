import type { Pool, SongView } from "@/bindings";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { useRequestState } from "@/lib/request";
import { useScope } from "@/lib/scope";
import { setSongPools } from "@/stores/custom-songs";
import { draftNow, useDraft } from "@/stores/draft";

/** The pools a song may join together: looping ones or one-shot ones,
 * never both. */
const POOL_CHOICES: { pools: Pool[]; label: string }[] = [
  { pools: ["area"], label: "Area" },
  { pools: ["battle"], label: "Battle" },
  { pools: ["area", "battle"], label: "Area and Battle" },
  { pools: ["fanfare"], label: "Fanfare" },
  { pools: ["event"], label: "Event" },
  { pools: ["fanfare", "event"], label: "Fanfare and Event" },
];

const keyOf = (pools: Pool[]) => pools.join("+");

/** Props for {@link PoolsSelect}. */
interface PoolsSelectProps {
  song: SongView;
}

/** The pools a song joins, written to the music folder's list as it
 * changes. Not shown without a folder to write it to. */
export function PoolsSelect({ song }: PoolsSelectProps) {
  const folder = useDraft((s) => s.config.music);
  const scope = useScope();
  const save = useRequestState();

  const set = (folder: string, key: string) => {
    const draft = draftNow(scope);
    return setSongPools(
      folder,
      song.path,
      key.split("+") as Pool[],
      draft.n64_rom,
      draft.audio.n64 ?? false,
    );
  };

  if (!folder) return null;

  return (
    <div className="w-48">
      <Select
        value={keyOf(song.pools)}
        disabled={save.busy}
        onValueChange={(key) => save.run(() => set(folder, key))}
      >
        <SelectTrigger className="w-full" aria-label={`${song.title}'s pools`}>
          <SelectValue />
        </SelectTrigger>
        <SelectContent align="start">
          {POOL_CHOICES.map((c) => (
            <SelectItem key={keyOf(c.pools)} value={keyOf(c.pools)}>
              {c.label}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    </div>
  );
}
