import { useEffect, useState } from "react";
import { commands } from "@/bindings";
import type { Listed } from "@/lib/mods";

/** Each of `paths` listed, again whenever the list changes. */
export function useListings(
  paths: string[],
): Record<string, Listed | undefined> {
  const [listed, setListed] = useState<Record<string, Listed>>({});

  const key = paths.join("\n");

  useEffect(() => {
    let live = true;
    for (const path of key.split("\n").filter(Boolean)) {
      commands.modFiles(path).then((r) => {
        const now = r.status === "ok" ? r.data : { error: r.error };
        if (live) setListed((l) => ({ ...l, [path]: now }));
      });
    }
    return () => {
      live = false;
    };
  }, [key]);

  return listed;
}
