import { Switch } from "@/components/ui/switch";
import { LIGHTS } from "@/lib/lights";
import { useBusy } from "@/lib/request";
import { useSaveDraft } from "@/lib/use-save-config";
import { LockButton } from "@/routes/settings/colors/lock-button";
import { ResetLook } from "@/routes/settings/colors/reset-look";
import { useDraft } from "@/stores/draft";

/** The towns' Christmas lights: their switch, lock and reset, as the
 * season has them. */
export function LightsRow() {
  return (
    <li className="flex flex-col gap-2 px-3 py-2.5">
      <div className="flex items-center gap-1">
        <span className="flex-1 font-medium text-sm">Christmas lights</span>
        <LockButton id={LIGHTS} label="Christmas lights" />
        <ResetLook field="christmas_lights" label="Christmas lights" />
      </div>
      <LightsSwitch />
      <p className="text-ink-muted text-xs">
        Strings of colored lights in Kakariko Village, the Market, Kokiri Forest
        and Lon Lon Ranch, in any season. Randomize leaves them as they are.
        They only show in the game.
      </p>
    </li>
  );
}

/** The lights' switch. Subscribes to it and the request. */
function LightsSwitch() {
  const on = useDraft((s) => s.config.christmas_lights);

  const store = useSaveDraft();
  const busy = useBusy();

  return (
    <Switch
      aria-label="Christmas lights"
      checked={on}
      onCheckedChange={(checked) =>
        store(() => ({ christmas_lights: checked }))
      }
      disabled={busy}
    />
  );
}
