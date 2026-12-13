import { useEffect } from "react";
import { install, installable } from "@/features/update/install";
import { message } from "@/lib/api";
import { toast } from "@/lib/toast";
import { useUpdate } from "@/stores/update";

/** How many places show an install now. */
let watchers = 0;

/** Asks the updater whether it can install `version`, once however many
 * places show it, and never on a source build: the release could hold less
 * than its commit. Forgets the install when the last place goes. */
export function useOffer(version: string) {
  useEffect(() => {
    if (!useUpdate.getState().release) return;
    watchers++;
    if (useUpdate.getState().offered !== version) {
      useUpdate.setState({ offered: version, installable: null });
      void installable(version).then((update) => {
        if (useUpdate.getState().offered === version)
          useUpdate.setPath("installable", update);
      });
    }
    return () => {
      watchers--;
      // A place that mounts again at once (strict mode) keeps the lookup.
      queueMicrotask(() => {
        if (watchers > 0) return;
        useUpdate.setState({
          offered: null,
          installable: null,
          progress: null,
          error: null,
        });
      });
    };
  }, [version]);
}

/** Downloads and installs what the updater offered, and restarts on it.
 * Rejects with the failure; whoever started it says so. */
export async function startInstall() {
  const { installable: update, progress } = useUpdate.getState();
  if (!update || progress) return;
  useUpdate.setPath("progress", { done: 0, total: null });
  try {
    await install(update, (p) => useUpdate.setPath("progress", p));
  } catch (e) {
    useUpdate.setPath("progress", null);
    throw e;
  }
}

/** What a failed install says: the way out first, the error after. */
export const failedInstall = (error: string) =>
  `The update didn't install. Try again, or download it from the release page\n\n${error}`;

/** Starts the install and keeps a failure for the card to show inline. */
export function installInCard() {
  useUpdate.setPath("error", null);
  startInstall().catch((e: unknown) => useUpdate.setPath("error", message(e)));
}

/** Starts the install from a Restart that has no room for its error
 * beside it (the foot's line, the app menu): a failure is a toast. */
export const restart = () =>
  startInstall().catch((e: unknown) => toast.error(failedInstall(message(e))));

/** Asks the updater about `version` for a Restart, and gives its handler. */
export function useRestart(version: string) {
  useOffer(version);
  return restart;
}
