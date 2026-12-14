import { useRequest } from "@/lib/request";
import { useScope } from "@/lib/scope";
import { toast } from "@/lib/toast";
import { type DraftChange, saveDraft } from "@/stores/draft";

/** Saves a draft change, in the scope around the caller, through the
 * request around it. */
export function useSaveDraft() {
  const { run } = useRequest();
  const scope = useScope();

  return (change: DraftChange) => run(() => saveDraft(change, scope));
}

/** Saves a draft change, in the scope around the caller, without holding
 * the request around it: for a list of rows, where each click is its own
 * change and none waits for the one before. Saves queue, and each change
 * is worked out from the draft the one before left. A failure is a toast. */
export function useSaveNow() {
  const scope = useScope();

  return (change: DraftChange) => {
    saveDraft(change, scope).catch((e) => toast.error(e));
  };
}
