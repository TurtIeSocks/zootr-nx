import {
  memo,
  useCallback,
  useEffect,
  useMemo,
  useReducer,
  useState,
} from "react";
import { useT } from "./hooks";
import { useDev, useUi } from "./stores";

// Each group runs into the next: the first line of each is reported. The
// marks sit inside their statements, since a comment after one hides the gap.
export function Crowded({ id }: { id: string }) {
  const name = useDev((s) => s.rows[id]);
  const open = useUi((s) => s.open);

  const t = useT(/* expect-error */);

  const [n, setN] = useState(/* expect-error */ 0);
  const [m, setM] = useState(0);

  const [count, add] = useReducer(/* expect-error */ (c: number) => c + 1, 0);

  const label = /* expect-error */ `${name} ${n}`;
  const onClick = () => setN(m);

  const again = useCallback(/* expect-error */ () => add(), []);

  const size = useMemo(/* expect-error */ () => label.length, [label]);

  useEffect(/* expect-error */ () => {
    // A callback's body is its own: nothing is asked of it.
    if (open) return;
    setM(count);
  }, [open, count]);

  if (!name) return /* expect-error */ null;

  if (size > 9) /* expect-error */ {
    return <input onChange={again} />;
  }

  return /* expect-error */ <button onClick={onClick}>{t(label)}</button>;
}

// The same body with its groups apart: nothing to report.
export function Apart({ id }: { id: string }) {
  const name = useDev((s) => s.rows[id]);
  const open = useUi((s) => s.open);

  const t = useT();

  const [n, setN] = useState(0);

  const label = `${name} ${n}`;
  const onClick = () => setN(n + 1);

  useEffect(() => {
    if (open) setN(0);
  }, [open]);

  if (!name) return null;

  return <button onClick={onClick}>{t(label)}</button>;
}

// A hook is held to it too, and a comment stays with the statement under it.
export function useLabel(id: string) {
  const name = useDev((s) => s.rows[id]);

  // The translator comes second.
  const t = useT(/* expect-error */);

  if (!name) return /* expect-error */ null;

  return /* expect-error */ t(name);
}

// A component written as an arrow, and one handed to memo by name.
export const Arrow = ({ n }: { n: number }) => {
  const twice = n * 2;

  return /* expect-error */ <i>{twice}</i>;
};

export const Wrapped = memo(function Wrapped({ n }: { n: number }) {
  const open = useUi((s) => s.open);

  const twice = /* expect-error */ n * 2;

  return /* expect-error */ <b>{open ? twice : n}</b>;
});

// A plain function is neither a component nor a hook.
export function twice(n: number) {
  const doubled = n * 2;
  return doubled;
}
