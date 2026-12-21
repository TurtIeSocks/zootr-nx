import {
  Clapperboard,
  Map as MapIcon,
  Mic,
  Music,
  Music2,
  Swords,
  Volume2,
} from "lucide-react";
import { useEffect, useState } from "react";
import type { TrackView } from "@/bindings";
import { FolderTabs } from "@/components/folder-tabs";
import { PageHeader } from "@/components/page-header";
import { SavedSets } from "@/components/saved-sets";
import { POOL_LABELS, type ShownPool, shuffleAll } from "@/lib/audio";
import { readTracks } from "@/lib/catalogs";
import { RequestProvider } from "@/lib/request-provider";
import { useSaveDraft } from "@/lib/use-save-config";
import { CustomMusic } from "@/routes/settings/audio/custom-music";
import { PoolSection } from "@/routes/settings/audio/pool-section";
import { usePlayer } from "@/routes/settings/audio/use-player";
import { PaneActions } from "@/routes/settings/shared/pane-actions";
import { useConfig } from "@/stores/config";

/** The pools the Voices tab stacks, each with its own mode. */
const VOICE_POOLS = [
  "voice-adult",
  "voice-child",
  "npc-voice",
] as const satisfies ShownPool[];

/** A folder tab: a music pool, or every voice pool together. */
type PoolTab = Exclude<ShownPool, (typeof VOICE_POOLS)[number]> | "voices";

const POOL_TABS: { id: PoolTab; label: string; icon: typeof Music }[] = [
  ...(
    [
      { id: "area", icon: MapIcon },
      { id: "battle", icon: Swords },
      { id: "event", icon: Clapperboard },
      { id: "fanfare", icon: Music },
      { id: "ocarina", icon: Music2 },
    ] satisfies { id: PoolTab; icon: typeof Music }[]
  ).map((p) => ({ ...p, label: POOL_LABELS[p.id] })),
  { id: "voices", label: "Voices", icon: Mic },
  { id: "sfx", label: POOL_LABELS.sfx, icon: Volume2 },
];

/** The game's music, each pool Vanilla, Shuffle or Random (NPC voices also
 * Chaos) and each track
 * following its pool, kept vanilla, or given a picked song. */
export function Audio() {
  return (
    <RequestProvider>
      <PageHeader
        title="Audio"
        help="audio"
        description="Shuffle the game's music, Link's voice and the NPCs' voices."
        actions={<Actions />}
      />
      <SavedSets
        kind="audio"
        id="audio-saved"
        words={{
          label: "Saved Audio Sets",
          hint: "Picking one loads its music below, replacing it. Save keeps the music below under the name, replacing a set with that name",
          noun: "audio set",
          unit: "choice",
          empty: "All music is vanilla",
          unsaved: "Not saved. The next seed still plays this music",
        }}
      />
      <CustomMusic />
      <Pools />
    </RequestProvider>
  );
}

/** Every track a seed can change, and why the catalog couldn't be read. */
function useCatalog() {
  const [tracks, setTracks] = useState<TrackView[]>([]);
  const [error, setError] = useState<string>();

  useEffect(() => {
    readTracks()
      .then(setTracks)
      .catch((e) => setError(String(e)));
  }, []);

  return { tracks, error };
}

/** Randomize, and the page's resets. */
function Actions() {
  const store = useSaveDraft();

  return (
    <PaneActions
      pane="audio"
      tip="Every pool on Shuffle. Tracks with their own pick keep it"
      onRandomize={() => store(shuffleAll)}
    />
  );
}

/** The tracks by pool, each pool's mode on top. */
function Pools() {
  const art = useConfig((s) => s.config.game_assets);
  const game = useConfig((s) => s.config.game);

  const { tracks, error } = useCatalog();
  const player = usePlayer();

  const [tab, setTab] = useState<PoolTab>("area");

  const listen = art && game !== null;
  const pools: readonly ShownPool[] = tab === "voices" ? VOICE_POOLS : [tab];

  const panel = (
    <div className="flex flex-col gap-3 p-4">
      {listen ? (
        player.error && <p className="text-danger text-xs">{player.error}</p>
      ) : (
        <p className="text-ink-muted text-xs">
          Turn on game assets in Settings to listen to each song.
        </p>
      )}
      <div className="flex flex-col gap-6">
        {pools.map((pool) => (
          <PoolSection
            key={pool}
            pool={pool}
            heading={pools.length > 1}
            tracks={tracks}
            player={listen ? player : null}
          />
        ))}
      </div>
    </div>
  );

  if (error) return <p className="text-danger text-sm">{error}</p>;

  return (
    <FolderTabs
      label="Music pools"
      value={tab}
      onValueChange={setTab}
      tabs={POOL_TABS.map((p) => ({ ...p, panel }))}
    />
  );
}
