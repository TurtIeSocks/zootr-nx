import { InlineError } from "@/components/callout";
import { useRequestError } from "@/lib/request";

/** Props for {@link RequestError}. */
export interface RequestErrorProps {
  className?: string;
}

/** Why the request around it failed, if it did and the request is
 * `inline`. Any other request toasts its failures. */
export function RequestError({ className }: RequestErrorProps) {
  return <InlineError error={useRequestError()} className={className} />;
}
