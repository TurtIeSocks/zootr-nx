import type { Point } from "@/lib/map/levels";
import { useShell } from "@/stores/shell";
import { facing, glided, type Sight } from "./sight";
import type { Stage } from "./stage";

/** How long a glide takes to go two thirds of the way, in ms: over a couple
 * of readings, so they run together. */
const GLIDE = 90;

/** How the game's camera looks at Link. */
export interface Look {
  at: Point;
  yaw: number;
  pitch: number;
}

/** Whether she's at work on the map: drawing, measuring or picking a spot
 * for a card. */
function working() {
  const { pen, outline, ruler, mapPick } = useShell.getState().pages ?? {};
  return !!(pen || outline || ruler || mapPick);
}

/** Turns `stage`'s view with the game's camera, and leans it too if
 * `tilts`: tell it each reading. It holds still while a button is down on
 * the map (a corner's drag) or she's at work on it, and goes on after. */
export function withGame(stage: Stage, tilts: boolean) {
  let look: Look | null = null;
  let frame = 0;
  let last = 0;
  let pressed = false;

  const glide = (now: number) => {
    frame = 0;
    if (!look || pressed || working()) return;
    const s = stage.sight();
    const to = facing(s, look.at, look.yaw, tilts ? look.pitch : undefined);
    if (there(s, to)) {
      last = 0;
      return;
    }
    const k = 1 - Math.exp(-(last ? now - last : 16) / GLIDE);
    last = now;
    stage.reveal(tilts ? look.at : null);
    stage.turn(glided(s, to, k));
    frame = requestAnimationFrame(glide);
  };
  const go = () => {
    frame ||= requestAnimationFrame(glide);
  };

  const down = () => {
    pressed = true;
  };
  const up = () => {
    pressed = false;
    last = 0;
    go();
  };
  stage.el.addEventListener("pointerdown", down, true);
  window.addEventListener("pointerup", up, true);
  window.addEventListener("pointercancel", up, true);
  stage.pin(true);

  return {
    to(next: Look) {
      look = next;
      go();
    },
    close() {
      cancelAnimationFrame(frame);
      stage.el.removeEventListener("pointerdown", down, true);
      window.removeEventListener("pointerup", up, true);
      window.removeEventListener("pointercancel", up, true);
      stage.pin(false);
      stage.reveal(null);
    },
  };
}

/** Whether `s` already looks as `to` does. */
const there = (s: Sight, to: Sight) =>
  s.yaw === to.yaw &&
  s.tilt === to.tilt &&
  s.at.every((v, i) => v === to.at[i]);
