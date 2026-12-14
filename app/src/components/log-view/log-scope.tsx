import { type ReactNode, useEffect, useState } from "react";
import { useLogKeys } from "@/components/log-view/keys";
import { CopyButton } from "@/components/log-view/log-tools";
import {
  createLog,
  LogContext,
  useLog,
  useLogStore,
} from "@/components/log-view/use-selection";
import { useCopied } from "@/lib/use-copied";

/** A log's store around `children`, its lines and their selection. A
 * drag ends on any pointer up. */
export function LogScope({ children }: { children: ReactNode }) {
  const [store] = useState(createLog);

  useEffect(() => {
    const { release } = store.getState();
    window.addEventListener("pointerup", release);
    return () => window.removeEventListener("pointerup", release);
  }, [store]);

  return <LogContext value={store}>{children}</LogContext>;
}

/** Props for {@link LinesCopyButton}. */
interface LinesCopyButtonProps<L extends { id: number }> {
  textOf: (lines: L[]) => string;
}

/** Copies the selected lines, or every one shown, with the keys of
 * {@link useLogKeys} wired up. */
export function LinesCopyButton<L extends { id: number }>({
  textOf,
}: LinesCopyButtonProps<L>) {
  const store = useLogStore();
  const { copied, copy } = useCopied();
  // The log draws its own lines, so `shown` holds its type.
  const shown = useLog((s) => s.shown) as L[];
  const ids = useLog((s) => s.ids);

  const selecting = ids.size > 0;
  const lines = selecting ? shown.filter((l) => ids.has(l.id)) : shown;
  const onCopy = () => copy("lines", textOf(lines));

  useLogKeys(store, onCopy);

  return (
    <CopyButton
      count={lines.length}
      selecting={selecting}
      copied={copied !== undefined}
      onCopy={onCopy}
    />
  );
}
