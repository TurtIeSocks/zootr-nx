import { type RefObject, useEffect } from "react";
import { commands, type Nearby } from "@/bindings";
import { stirred, useNearby, ways } from "@/lib/checks/nearby";
import { useChecks } from "@/stores/checks";
import { trackedRun, usePlayingNow } from "@/stores/tracked";
import { useUi } from "@/stores/ui";

/** A row's menu or its text dialog, open: Nearest holds its order. */
const OPEN = '[role="menu"], [role="dialog"]';

/** How often Nearest asks where Link is, in ms. */
const POLL = 1000;

/** While Nearest shows and the run plays, asks every second how near each
 * check is, keeping the answer in {@link useNearby} once Link has gone far
 * enough to sort again. While `held` (the pointer on the list, a menu or
 * dialog open) a new order waits, so rows never jump under the cursor.
 * Otherwise there's no answer, and the list goes by area. */
export function useNearestPoll(held: RefObject<boolean>) {
  const sort = useUi((s) => s.checks.sort);

  const on = usePlayingNow() && sort === "near";

  useEffect(() => {
    const holding = () => held.current || !!document.querySelector(OPEN);
    if (!on) return;
    let live = true;
    let waiting: Nearby | null = null;
    const ask = async () => {
      if (document.hidden) return;
      const doors = ways(useChecks.getState().doors);
      const got = await commands.checksNearby(trackedRun(), doors);
      if (!live || got.status !== "ok") return;
      const was = useNearby.getState().nearby;
      if (stirred(waiting ?? was, got.data)) waiting = got.data;
      if (waiting && (was === null || !holding())) {
        useNearby.setState({ nearby: waiting });
        waiting = null;
      }
    };
    void ask();
    const timer = setInterval(ask, POLL);
    return () => {
      live = false;
      clearInterval(timer);
      useNearby.setState({ nearby: null });
    };
  }, [on, held]);
}
