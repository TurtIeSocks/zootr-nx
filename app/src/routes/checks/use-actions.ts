import {
  Check,
  type LucideIcon,
  Pencil,
  SkipForward,
  StickyNote,
  X,
} from "lucide-react";
import type { Row } from "@/bindings";
import { type Edit, nameOf } from "@/lib/checks/rows";
import { useRequest } from "@/lib/request";
import { mark } from "@/stores/checks";
import { openCheckText } from "@/stores/shell";

/** One thing a row's actions do. */
interface Action {
  label: string;
  /** What a screen reader hears on its inline button. */
  aria: string;
  icon: LucideIcon;
  run: () => void;
  /** Left off the inline buttons: the status icon does it. */
  menuOnly?: boolean;
}

/** What can be done to `row`, through its request: skip, get by hand,
 * note, rename (a check with a flag), clear its mark (a marked one). Note
 * and Rename open the text dialog. */
export function useActions(row: Row): Action[] {
  const marking = useRequest();

  const edit = (e: Edit) => openCheckText(row.spot.hash, e);
  const setMark = (m: Parameters<typeof mark>[1]) =>
    marking.run(() => mark(row.spot.hash, m));
  const name = nameOf(row);

  return [
    {
      label: "Skip",
      aria: `Skip ${name}`,
      icon: SkipForward,
      run: () => setMark({ kind: "Skipped" }),
    },
    {
      label: "Got it",
      aria: `Got it ${name}`,
      icon: Check,
      run: () => setMark({ kind: "Got" }),
      menuOnly: true,
    },
    {
      label: "Note…",
      aria: `Note on ${name}`,
      icon: StickyNote,
      run: () => edit("Note"),
    },
    ...(row.flag !== null
      ? [
          {
            label: "Rename…",
            aria: `Rename ${name}`,
            icon: Pencil,
            run: () => edit("Name"),
          },
        ]
      : []),
    ...(row.mark
      ? [
          {
            label: "Clear Mark",
            aria: `Clear the mark on ${name}`,
            icon: X,
            run: () => setMark(null),
          },
        ]
      : []),
  ];
}
