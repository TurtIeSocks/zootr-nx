import type { StoreApi } from "zustand";
import { commands } from "@/bindings";
import type { PanelState } from "@/features/map-view/panel-store";
import { versionOf } from "@/features/map-view/rooms-data";
import { call } from "@/lib/api";
import { toast } from "@/lib/toast";

/** Says `text` of the edit that made `version` of the logic, with an Undo
 * that says `undone`. The next change to the logic takes it away. */
export function offerUndo(
  panel: StoreApi<PanelState>,
  { text, undone, version }: { text: string; undone: string; version: number },
) {
  const id = toast.success(text, {
    lasting: true,
    action: { label: "Undo", run: () => void undo(undone) },
  });
  const stop = panel.subscribe((s) => {
    if (versionOf(s) <= version) return;
    stop();
    toast.dismiss(id);
  });
}

/** Puts back what the last edit changed. */
async function undo(undone: string) {
  try {
    await call(commands.devUndo());
    toast.success(undone);
  } catch (e) {
    toast.error(e);
  }
}
