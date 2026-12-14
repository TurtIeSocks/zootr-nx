import { useMemo, useState } from "react";
import type { Edit, Intent, ItemsView } from "@/bindings";
import { InlineError } from "@/components/callout";
import { Card } from "@/components/card";
import { message } from "@/lib/api";
import { Column } from "./column";
import { main, numbered, SIDE } from "./layout";
import { StatusPanel } from "./status-panel";

/** Props for {@link ItemsEditor}. */
export interface ItemsEditorProps {
  view: ItemsView;
  /** Takes a click on cell `at`. A throw shows above the grid. */
  onClick: (at: number, intent: Intent) => Promise<void>;
  /** Takes a Status field's new value. A throw shows under the field.
   * Needed only when `view.status` has fields. */
  onStatus?: (edit: Edit) => Promise<void>;
  /** Why each lock `view.locked` indexes holds ("From Met Zelda", "Needs
   * King Zora Moved"), a locked tile's tooltip. */
  locks?: string[];
}

/** Link's status, then his items as the tracker lays them out. A click on
 * a tile goes up a tier, a right click or Backspace down. The Save page and the
 * settings' starting inventory both draw it. */
export function ItemsEditor({
  view,
  onClick,
  onStatus,
  locks = [],
}: ItemsEditorProps) {
  // biome-ignore lint/plugin: a click on any tile sets it, from the columns, and the line above the grid reads it, so the two meet here
  const [error, setError] = useState<string>();

  const side = view.sections.filter((p) => p.shown && SIDE.includes(p.section));
  const click = (at: number, intent: Intent) => {
    setError(undefined);
    onClick(at, intent).catch((e) => setError(message(e)));
  };

  const cells = useMemo(() => numbered(view.cells), [view.cells]);

  return (
    <div className="flex flex-col gap-4">
      {view.status.length > 0 && onStatus && (
        <StatusPanel fields={view.status} onCommit={onStatus} />
      )}
      <InlineError error={error} />
      <Card>
        <div className="flex items-start gap-x-12 p-4">
          <div className="flex flex-wrap items-start gap-x-12 gap-y-5">
            {main(view.sections).map((column) => (
              <Column
                key={column[0]?.section}
                view={view}
                cells={cells}
                placements={column}
                onClick={click}
                locks={locks}
              />
            ))}
          </div>
          {side.length > 0 && (
            <Column
              view={view}
              cells={cells}
              placements={side}
              onClick={click}
              locks={locks}
            />
          )}
        </div>
      </Card>
    </div>
  );
}
