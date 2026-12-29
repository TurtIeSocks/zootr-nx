import { loadHooks, type Target } from "@/features/map-view/hooks-data";
import { useFetched } from "@/features/map-view/use-fetched";
import { useLoad } from "@/lib/use-load";

/** Map `map`'s hookshot targets, then the checks Link fetches, each with the
 * floor in each weapon's reach. */
export function useTargets(map: string): Target[] {
  const hooks = useLoad(loadHooks, map, true);
  const fetched = useFetched(map);

  const targets = hooks.status === "ok" ? hooks.data : [];

  return [
    ...targets.map((hook, i) => ({ id: String(i), hook, comes: false })),
    ...fetched.map((hook) => ({
      id: `check:${hook.hash}`,
      hook,
      comes: true,
    })),
  ];
}
