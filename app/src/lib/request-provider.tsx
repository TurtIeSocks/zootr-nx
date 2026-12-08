import type { PropsWithChildren } from "react";
import {
  RequestContext,
  type RequestOptions,
  useRequestState,
} from "@/lib/request";

/** Gives its subtree one request to share, read with `useRequest`. Its
 * failures are toasts, or with `inline` kept for the subtree to draw. */
export function RequestProvider({
  inline,
  children,
}: PropsWithChildren<RequestOptions>) {
  return (
    <RequestContext value={useRequestState({ inline })}>
      {children}
    </RequestContext>
  );
}
