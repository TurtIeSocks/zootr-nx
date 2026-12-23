import { RotateCcw } from "lucide-react";
import type { SeasonPick } from "@/bindings";
import { TipButton } from "@/components/tip-button";
import { Segmented } from "@/components/ui/segmented";
import { Switch } from "@/components/ui/switch";
import { useBusy } from "@/lib/request";
import { SEASON, SEASONS, seasonOf } from "@/lib/season";
import { useSaveDraft } from "@/lib/use-save-config";
import { LockButton } from "@/routes/settings/colors/lock-button";
import { useDraft } from "@/stores/draft";

/** The world's season: its switch, lock and reset, as a palette's row has
 * them. */
export function SeasonRow() {
  return (
    <li className="flex flex-col gap-2 px-3 py-2.5">
      <div className="flex items-center gap-1">
        <span className="flex-1 font-medium text-sm">Season</span>
        <LockButton id={SEASON} label="Season" />
        <ResetSeason />
      </div>
      <SeasonSwitch />
      <Snowstorm />
      <p className="text-ink-muted text-xs">
        Winter lays snow on the ground and the trees, and it falls outdoors.
        Autumn turns the leaves and the grass orange and brown. It only shows in
        the game.
      </p>
    </li>
  );
}

/** Puts the season back to vanilla. Subscribes to whether it's off it and
 * the request. */
function ResetSeason() {
  const vanilla = useDraft((s) => s.config.season === "vanilla");

  const store = useSaveDraft();
  const busy = useBusy();

  return (
    <TipButton
      label="Reset Season"
      tip="Back to vanilla"
      size="icon"
      variant="ghost"
      disabled={busy || vanilla}
      onClick={() => store(() => ({ season: "vanilla" }))}
    >
      <RotateCcw />
    </TipButton>
  );
}

/** The seasons to pick from. Subscribes to the pick and the request. */
function SeasonSwitch() {
  const season = useDraft((s) => seasonOf(s.config.season));

  const store = useSaveDraft();
  const busy = useBusy();

  return (
    <Segmented
      options={SEASONS}
      value={season}
      onValueChange={(pick: SeasonPick) => store(() => ({ season: pick }))}
      disabled={busy}
      aria-label="Season"
    />
  );
}

/** Winter's snow as a storm, offered in winter alone. Subscribes to whether
 * it's winter. */
function Snowstorm() {
  const winter = useDraft((s) => seasonOf(s.config.season) === "winter");

  if (!winter) return null;

  return (
    <div className="flex items-center gap-2 text-sm">
      <StormSwitch />
      <label htmlFor="snowstorm">Snowstorm</label>
      <span className="text-ink-muted text-xs">
        A gray sky and thick fog. It hides the far view and a sky color
      </span>
    </div>
  );
}

/** The storm's switch. Subscribes to it and the request. */
function StormSwitch() {
  const storm = useDraft((s) => s.config.season === "snowstorm");

  const store = useSaveDraft();
  const busy = useBusy();

  return (
    <Switch
      id="snowstorm"
      checked={storm}
      onCheckedChange={(on) =>
        store(() => ({ season: on ? "snowstorm" : "winter" }))
      }
      disabled={busy}
    />
  );
}
