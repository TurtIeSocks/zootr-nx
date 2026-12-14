import type { ReactNode } from "react";
import { useControllableState } from "./color-picker.hooks";
import { RecentsContext, SetRecentsContext } from "./color-picker.recents";

/** Props for {@link Recents}. */
interface RecentsProps {
  /** Controlled recents. */
  history?: readonly string[];
  /** Uncontrolled initial recents. */
  defaultHistory?: readonly string[];
  onHistoryChange?: (next: readonly string[]) => void;
  children: ReactNode;
}

/** Keeps a picker's recent colors, controlled or not, and offers them to
 * the picker and its recents row. Holds the state apart from the picker's
 * parts, so only what reads it draws when a color is committed. */
export function Recents({
  history,
  defaultHistory,
  onHistoryChange,
  children,
}: RecentsProps) {
  const [recents, setRecents] = useControllableState<readonly string[]>({
    prop: history,
    defaultProp: defaultHistory ?? [],
    onChange: onHistoryChange,
  });

  return (
    <RecentsContext value={recents}>
      <SetRecentsContext value={setRecents}>{children}</SetRecentsContext>
    </RecentsContext>
  );
}
