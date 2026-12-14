import { useCallback, useEffect, useMemo, useState } from "react";
import { useT } from "./hooks";
import { useDev, useUi } from "./stores";

// Each statement that can move up to its group is reported.
export function Jumbled({ id }: { id: string }) {
  const t = useT();

  const name = useDev((s) => s.rows[id]); // expect-error

  const label = `${name} ${id}`;

  const [n, setN] = useState(0); // expect-error

  const size = useMemo(() => label.length, [label]);

  const open = useUi((s) => s.open); // expect-error

  useEffect(() => {
    setN(size);
  }, [size]);

  const shown = open ? n : 0; // expect-error

  return <b>{t(String(shown))}</b>;
}

// One that reads what stands above it stays below it: the subscription
// needs the key, and the callback the memo.
export function Held({ id }: { id: string }) {
  const t = useT();

  const [tab, setTab] = useState("a");

  const key = `${id}:${tab}`;

  const row = useDev((s) => s.rows[key]);

  const size = useMemo(() => String(row).length, [row]);

  const again = useCallback(() => setTab(String(size)), [size]);

  return <button onClick={again}>{t(key)}</button>;
}

// Nothing moves across an early return: what follows one may lean on it.
export function Guarded({ id }: { id: string }) {
  const label = id.trim();

  if (!label) return null;

  const name = useDev((s) => s.rows[label]);

  return <b>{name}</b>;
}

// A hook is held to it too.
export function useShown(id: string) {
  const [n] = useState(0);

  const open = useUi((s) => s.open); // expect-error

  return open ? n : id.length;
}

// A plain function is neither a component nor a hook.
export function plain(id: string) {
  const label = id.trim();
  const name = useDev.getState().rows[label];
  const t = useT();
  return t(String(name));
}
