import { useEffect, useEffectEvent } from "react";
import { commands } from "@/bindings";
import { Button } from "@/components/ui/button";
import { Slider } from "@/components/ui/slider";
import { atWork } from "@/features/map-view/at-work";
import { coveredIn, setDrafts } from "@/features/map-view/link-drafts";
import { pickPaint } from "@/features/map-view/paint-tool";
import { usePanel } from "@/features/map-view/panel-store";
import { useMapShown } from "@/features/map-view/use-map-shown";
import { call } from "@/lib/api";
import { toast } from "@/lib/toast";
import { useShell } from "@/stores/shell";
import { useUi } from "@/stores/ui";

/** How far Link is counted on to jump, and the button that finds the
 * drafts. */
export function FindLinkDrafts() {
  return (
    <>
      <div className="flex items-center gap-2 text-xs">
        <span className="shrink-0">How far Link jumps</span>
        <JumpSlider />
        <JumpSaid />
      </div>
      <FindButton />
      <Find />
    </>
  );
}

/** The share of his longest jump, the same one auto paint has. */
const useJumps = () => useUi((s) => s.mapPaint.jumps);

function JumpSlider() {
  const jumps = useJumps();

  return (
    <Slider
      aria-label="How far Link jumps"
      min={50}
      max={100}
      step={5}
      value={[jumps]}
      onValueChange={([to = jumps]) => pickPaint({ jumps: to })}
    />
  );
}

function JumpSaid() {
  const jumps = useJumps();

  return (
    <span className="w-10 shrink-0 text-right tabular-nums">{jumps} %</span>
  );
}

/** Finds them, which takes a while, so it waits to be asked. Pressed again
 * it stops. */
function FindButton() {
  const busy = useShell((s) => s.pages?.linkDrafts?.finding) ?? false;

  return (
    <Button
      size="sm"
      variant={busy ? "secondary" : "default"}
      onClick={() => setDrafts({ finding: busy ? undefined : true })}
    >
      {busy ? "Stop" : "Draft"}
    </Button>
  );
}

/** The next search's id, which a stop names: far from the zone drafts',
 * which stop by the same command. */
let next = 1_000_000;

/** Runs the search while it's asked for. */
function Find() {
  const asked = useShell((s) => s.pages?.linkDrafts?.finding);

  const state = usePanel((s) => s.state);
  const level = usePanel((s) => s.level);
  const shown = useMapShown(state, level);

  const find = useEffectEvent(async (id: number) => {
    const { jumps } = useUi.getState().mapPaint;
    const found = await atWork("Drafting links", () =>
      call(commands.mapLinkDrafts(level.area ?? "", shown, jumps, id)),
    );
    return { found, covered: await coveredIn(found) };
  });

  useEffect(() => {
    if (!asked) return;
    const id = next++;
    let live = false;
    // Put away before it starts, it's still asked for.
    const start = setTimeout(() => {
      live = true;
      find(id)
        .then((drafts) => live && setDrafts({ ...drafts, picked: undefined }))
        .catch((e) => live && toast.error(e))
        .finally(() => {
          if (!live) return;
          live = false;
          setDrafts({ finding: undefined });
        });
    });
    return () => {
      clearTimeout(start);
      if (!live) return;
      live = false;
      void commands.mapDraftsStop(id);
    };
  }, [asked]);

  return null;
}
