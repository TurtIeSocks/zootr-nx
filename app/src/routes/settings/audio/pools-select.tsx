import type { Pool, SongView } from "@/bindings";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { setN64Pools } from "@/lib/audio";
import { useRequestState } from "@/lib/request";
import { useScope } from "@/lib/scope";
import { reloadSongs, setSongPools } from "@/stores/custom-songs";
import { draftNow, saveDraft } from "@/stores/draft";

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

/** The pools a song joins, written as it changes: a folder's song to its
 * folder's list, the songs then read again, and an N64 song to the audio
 * draft. */
export function PoolsSelect({ song }: PoolsSelectProps) {
  const scope = useScope();
  const save = useRequestState();

  const set = async (key: string) => {
    const pools = key.split("+") as Pool[];
    if (song.folder === null) {
      await saveDraft(setN64Pools(song.path, pools), scope);
      return;
    }
    await setSongPools(song.folder, song.path, pools);
    await reloadSongs(draftNow(scope));
  };

  return (
    <div className="w-48">
      <Select
        value={keyOf(song.pools)}
        disabled={save.busy}
        onValueChange={(key) => save.run(() => set(key))}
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
