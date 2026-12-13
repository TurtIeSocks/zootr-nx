import type { Update } from "@tauri-apps/plugin-updater";
import { useEffect, useState } from "react";
import { install, installable, type Progress } from "@/features/update/install";
import { message } from "@/lib/api";
import { CLOSE_GAME } from "@/lib/config";
import { toast } from "@/lib/toast";
import { useSeeds } from "@/stores/seeds";
import { useUpdate } from "@/stores/update";

/** Install & restart, once the updater can install `version`, and never
 * on a source build: the release could hold less than its commit. Held
 * while a game runs: the restart would drop its bridge and tracker. */
export function useInstall(version: string) {
  const [update, setUpdate] = useState<Update | null>(null);
  const [progress, setProgress] = useState<Progress | null>(null);
  const [error, setError] = useState<string | null>(null);
  const running = useSeeds((s) => s.running);
  const release = useUpdate((s) => s.release);
  useEffect(() => {
    if (!release) return;
    let live = true;
    void installable(version).then((u) => live && setUpdate(u));
    return () => {
      live = false;
    };
  }, [version, release]);
  const go = () => {
    if (!update) return;
    setError(null);
    setProgress({ done: 0, total: null });
    install(update, setProgress).catch((e: unknown) => {
      setProgress(null);
      setError(message(e));
    });
  };
  return { update, progress, error, running, go };
}

export type InstallState = ReturnType<typeof useInstall>;

/** What a failed install says: the way out first, the error after. */
export const failedInstall = (error: string) =>
  `The update didn't install. Try again, or download it from the release page\n\n${error}`;

/** The install as a Restart that has no room for its error beside it (the
 * foot's line, the app menu): a failure is a toast. `why` is what holds it
 * back, or false. */
export function useRestart(version: string) {
  const state = useInstall(version);
  const { error, running } = state;
  useEffect(() => {
    if (error) toast.error(failedInstall(error));
  }, [error]);
  return { ...state, why: running && CLOSE_GAME };
}
