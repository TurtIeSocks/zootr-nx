import { commands, type Intent, type ItemsView } from "@/bindings";
import { ItemsEditor } from "@/features/items-editor";
import { call } from "@/lib/api";
import { stage, stageFrom } from "@/lib/save/tabs";
import { useRoute } from "@/stores/route";

/** The Save page's Items tab: the editor, its clicks and Status fields
 * staged on the slot. */
export function ItemsTab({ view }: { view: ItemsView }) {
  return (
    <ItemsEditor
      place="save"
      view={view}
      onClick={clickCell}
      onStatus={(edit) => stage([edit])}
    />
  );
}

/** Asks what a click on cell `at` changes, and stages it. */
const clickCell = (at: number, intent: Intent) =>
  stageFrom((slot, pending) =>
    call(
      commands.saveClick(slot, pending, at, intent, useRoute.getState().run),
    ),
  );
