import { type ReactNode, useEffect, useMemo, useState } from "react";
import { SeenContext } from "@/routes/live/use-fresh";
import { useLive } from "@/stores/live";
import { useUi } from "@/stores/ui";

/** Marks everything up to `next` as looked at. */
const look = () => {
  const { session, next } = useLive.getState();
  useUi.setPath("live.seen", { log: session?.log ?? null, id: next });
};

/** Props for {@link FreshScope}. */
interface FreshScopeProps {
  children: ReactNode;
}

/** Hands the rows what was looked at before the page opened. Everything up
 * to now counts as looked at while the page is open. Subscribes to the
 * log being written, but hands on only whether it differs from the one
 * looked at, so a new log after another new one leaves the rows alone. */
export function FreshScope({ children }: FreshScopeProps) {
  const now = useLive((s) => s.session?.log ?? null);

  const [last] = useState(() => useUi.getPath("live.seen"));

  useEffect(() => {
    look();
    return useLive.subscribePath("next", look);
  }, []);

  const other = now !== last.log;

  const seen = useMemo(() => ({ other, from: last.id }), [other, last.id]);

  return <SeenContext value={seen}>{children}</SeenContext>;
}
