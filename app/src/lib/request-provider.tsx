import { type PropsWithChildren, useMemo } from "react";
import {
  RequestActionsContext,
  RequestBusyContext,
  type RequestOptions,
  RequestSaidContext,
  useRequestState,
} from "@/lib/request";

/** Gives its subtree one request to share, read with `useRun`, `useBusy` and
 * the like. Its failures are toasts, or with `inline` kept for the subtree to
 * draw. */
export function RequestProvider({
  inline,
  children,
}: PropsWithChildren<RequestOptions>) {
  const { busy, said, run, clear } = useRequestState({ inline });

  const actions = useMemo(() => ({ run, clear }), [run, clear]);
  const box = useMemo(() => ({ said }), [said]);

  return (
    <RequestActionsContext value={actions}>
      <RequestBusyContext value={busy}>
        <RequestSaidContext value={box}>{children}</RequestSaidContext>
      </RequestBusyContext>
    </RequestActionsContext>
  );
}
