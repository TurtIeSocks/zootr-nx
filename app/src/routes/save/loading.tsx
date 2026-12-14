import type { ReactNode } from "react";
import { InlineError } from "@/components/callout";
import { Spinner } from "@/components/load-gate";
import type { Loaded } from "@/lib/use-load";

/** Props for {@link Loading}. */
interface LoadingProps<T> {
  loaded: Loaded<T>;
  children: (data: T) => ReactNode;
}

/** A load's data once in, why it failed, or a spinner. */
export function Loading<T>({ loaded, children }: LoadingProps<T>) {
  if (loaded.status === "ok") return children(loaded.data);

  if (loaded.status === "error") return <InlineError error={loaded.error} />;

  return <Spinner />;
}
