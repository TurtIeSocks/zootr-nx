import { targetNames } from "@/features/runs";
import { useConfig } from "@/stores/config";

/** The draft's target if it is still one of `names`, else the first. */
export const resolveTarget = (names: string[], target: string) =>
  names.includes(target) ? target : (names[0] ?? "");

/** The same, read now from the config, with the names in the order the
 * target field lists them. */
export function pickedTarget(target: string) {
  const { targets, picked } = useConfig.getState().config;
  return resolveTarget(targetNames(targets, picked), target);
}
