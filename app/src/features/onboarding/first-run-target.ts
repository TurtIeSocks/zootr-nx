import { useConfig } from "@/stores/config";

/** The draft's target if it is still one of `names`, else the first. */
export const resolveTarget = (names: string[], target: string) =>
  names.includes(target) ? target : (names[0] ?? "");

/** The same, read now from the config: the picked target leads the names
 * as the target field lists them. */
export function pickedTarget(target: string) {
  const { targets, picked } = useConfig.getState().config;
  const names = targets.map((t) => t.name);
  const first = picked && names.includes(picked) ? picked : names[0];
  return names.includes(target) ? target : (first ?? "");
}
