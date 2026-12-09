import { useRequest } from "@/lib/request";
import { useScope } from "@/lib/scope";
import { type DraftChange, saveDraft } from "@/stores/draft";

/** Saves a draft change, in the scope around the caller, through the
 * request around it. */
export function useSaveDraft() {
  const { run } = useRequest();
  const scope = useScope();
  return (change: DraftChange) => run(() => saveDraft(change, scope));
}
