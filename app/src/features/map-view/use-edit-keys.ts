import { useEffect } from "react";
import { turnEdit } from "@/features/map-view/logic-edits";
import { redoDraw, undoDraw } from "@/features/map-view/outline-draft";
import { usePanelStore } from "@/features/map-view/panel-store";
import { deleteOpenZone } from "@/features/map-view/zone-delete";
import { typing } from "@/lib/typing";
import { useShell } from "@/stores/shell";

/** What a key press asks for: ⌘Z (Ctrl+Z) an undo, ⇧⌘Z (Ctrl+Shift+Z) and
 * Ctrl+Y a redo. */
function asked(e: KeyboardEvent) {
  if (!(e.metaKey || e.ctrlKey) || e.altKey) return null;
  const key = e.key.toLowerCase();
  if (key === "z") return e.shiftKey ? "redo" : "undo";
  return key === "y" && e.ctrlKey ? "redo" : null;
}

/** Whether a press deletes the zone open: Delete, or the Mac's, which is a
 * Backspace. Not in a dialog, a menu or a list, nor where an outline being
 * drawn took it. */
const deletes = (e: KeyboardEvent) =>
  (e.key === "Delete" || e.key === "Backspace") &&
  !(e.metaKey || e.ctrlKey || e.altKey || e.shiftKey || e.defaultPrevented) &&
  !(e.target instanceof Element && e.target.closest(OVER));

/** What takes the keys while it's open. */
const OVER = "[role=dialog],[role=alertdialog],[role=menu],[role=listbox]";

/** While `on`, the undo and redo keys: of the outline being drawn, or else
 * of the editor's saves. And Delete, which takes the zone whose card is
 * open. In a text box they're the text's. */
export function useEditKeys(on: boolean) {
  const panel = usePanelStore();

  useEffect(() => {
    if (!on) return;
    const key = (e: KeyboardEvent) => {
      if (typing(e)) return;
      const ask = asked(e);
      const drawn = useShell.getState().pages?.outline;
      if (!ask) {
        if (deletes(e) && !e.repeat && !drawn) void deleteOpenZone(panel);
        return;
      }
      e.preventDefault();
      if (e.repeat) return;
      if (ask === "undo") drawn ? undoDraw() : void turnEdit(panel);
      else if (!drawn || redoDraw()) void turnEdit(panel, true);
    };
    window.addEventListener("keydown", key, true);
    return () => window.removeEventListener("keydown", key, true);
  }, [on, panel]);
}
