import type { Follower } from "@/features/map-view/view-3d";
import type { Stage } from "./stage";

/** How long the view keeps still before what's behind ground fades, in
 * ms. */
const STILL = 120;

/** How solid a mark is behind ground. */
const FAINT = 0.35;

/** Keeps what's drawn over `stage`'s picture in its place. */
export function openFollowers(stage: Stage) {
  const all = new Set<Follower>();
  let still = 0;

  const fade = () => {
    const seen = [...all].filter((f) => f.at);
    const hidden = stage.hidden(seen.map((f) => f.at ?? [0, 0, 0]));
    seen.forEach((f, i) => {
      const solid = hidden[i] ? `${FAINT}` : "";
      if (f.el.style.opacity !== solid) f.el.style.opacity = solid;
    });
  };
  const settle = () => {
    clearTimeout(still);
    still = window.setTimeout(fade, STILL);
  };
  const stop = stage.placed(() => {
    for (const f of all) f.draw(stage.project);
    settle();
  });

  return {
    follow(f: Follower) {
      all.add(f);
      f.draw(stage.project);
      if (f.at) settle();
      return () => {
        all.delete(f);
      };
    },
    close() {
      clearTimeout(still);
      stop();
      all.clear();
    },
  };
}
