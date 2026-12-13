import { useMemo } from "react";
import { useConfig } from "@/stores/config";

/** What a new playthrough is asked: its target, name and description. */
export interface RunDraft {
  target: string;
  name: string;
  note: string;
}

/** The targets by name, the picked one first. */
export function useTargetNames() {
  const targets = useConfig((s) => s.config.targets);
  const picked = useConfig((s) => s.config.picked);
  return useMemo(() => {
    const names = targets.map((t) => t.name);
    return picked && names.includes(picked)
      ? [picked, ...names.filter((n) => n !== picked)]
      : names;
  }, [targets, picked]);
}
