import { useRequest } from "@/lib/request";
import { useScope } from "@/lib/scope";
import { saveConfig } from "@/stores/config";
import { type DraftChange, saveDraft } from "@/stores/draft";

/** Saves a config change through the request around the caller. */
export function useSaveConfig() {
  const { run } = useRequest();
  return (change: Parameters<typeof saveConfig>[0]) =>
    run(() => saveConfig(change));
}

/** Saves a draft change, in the scope around the caller, through the
 * request around it. */
export function useSaveDraft() {
  const { run } = useRequest();
  const scope = useScope();
  return (change: DraftChange) => run(() => saveDraft(change, scope));
}
