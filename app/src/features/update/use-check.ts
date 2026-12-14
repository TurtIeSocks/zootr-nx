import { useEffect, useState } from "react";
import { type Checked, checkNow } from "@/stores/update";

/** How long what a check found stays said. */
const SHOWN = 4000;

/** What a check found, in words. A newer release needs none: the sidebar's
 * notice shows it. */
const SAID: Partial<Record<Checked, string>> = {
  current: "Up to date",
  failed: "Couldn't check",
};

/** Checking for a newer release now, even with checks off: whether it's
 * running, what it found for a moment after, and how to start it. */
export function useCheck() {
  const [state, setState] = useState<Checked | "checking" | null>(null);

  useEffect(() => {
    if (state === null || state === "checking") return;
    const timer = setTimeout(() => setState(null), SHOWN);
    return () => clearTimeout(timer);
  }, [state]);

  const checking = state === "checking";

  return {
    checking,
    said: state && !checking ? SAID[state] : undefined,
    run: async () => {
      setState("checking");
      setState(await checkNow());
    },
  };
}
