import React, { type ReactNode, useEffect, useMemo } from "react";
import type { Edit, Intent, ItemsView, Placement, Section } from "@/bindings";
import { InlineError } from "@/components/callout";
import { Card } from "@/components/card";
import { message } from "@/lib/api";
import type { ItemsPlace } from "@/stores/moments-pages";
import { useShell } from "@/stores/shell";
import { Column } from "./column";
import { main, numbered, SIDE } from "./layout";
import { StatusPanel } from "./status-panel";

/** Props for {@link ItemsEditor}. */
export interface ItemsEditorProps {
  /** Where it is drawn, which its error is kept under: "save" on the Save
   * page, "settings" in the starting inventory. */
  place: ItemsPlace;
  view: ItemsView;
  /** Takes a click on cell `at`. A throw shows above the grid. */
  onClick: (at: number, intent: Intent) => Promise<void>;
  /** Takes a Status field's new value. A throw shows under the field.
   * Needed only when `view.status` has fields. */
  onStatus?: (edit: Edit) => Promise<void>;
  /** Why each lock `view.locked` indexes holds ("From Met Zelda", "Needs
   * King Zora Moved"), a locked tile's tooltip. */
  locks?: string[];
  layout?: Placement[];
  /** Drawn above each section's title: the goal builder's steppers. */
  header?: (section: Section) => ReactNode;
}

const EMPTY_LOCKS: Required<ItemsEditorProps>["locks"] = [];

/** Link's status, then his items as the tracker lays them out. A click on
 * a tile goes up a tier, a right click or Backspace down. The Save page and the
 * settings' starting inventory both draw it. */
export function ItemsEditor({
  place,
  view,
  onClick,
  onStatus,
  locks = EMPTY_LOCKS,
  layout,
  header,
}: ItemsEditorProps) {
  const side = view.sections.filter((p) => p.shown && SIDE.includes(p.section));
  const columns = layout ? [layout] : main(view.sections);

  const click = React.useCallback(
    (at: number, intent: Intent) => {
      useShell.setPath(`pages.itemsEditor.${place}.error`, undefined);
      onClick(at, intent).catch((e) =>
        useShell.setPath(`pages.itemsEditor.${place}.error`, message(e)),
      );
    },
    [onClick, place],
  );

  const cells = useMemo(() => numbered(view.cells), [view.cells]);

  // The error goes with the editor.
  useEffect(
    () => () => useShell.setPath(`pages.itemsEditor.${place}.error`, undefined),
    [place],
  );

  return (
    <div className="flex flex-col gap-4">
      {view.status.length > 0 && onStatus && (
        <StatusPanel fields={view.status} onCommit={onStatus} />
      )}
      <ItemsError place={place} />
      <Card>
        <div className="flex items-start gap-x-12 p-4">
          <div className="flex flex-wrap items-start gap-x-12 gap-y-5">
            {columns.map((column) => (
              <Column
                key={column[0]?.section}
                view={view}
                cells={cells}
                placements={column}
                onClick={click}
                locks={locks}
                header={header}
              />
            ))}
          </div>
          {!layout && side.length > 0 && (
            <Column
              view={view}
              cells={cells}
              placements={side}
              onClick={click}
              locks={locks}
              header={header}
            />
          )}
        </div>
      </Card>
    </div>
  );
}

/** Why the last click failed, above the grid. Subscribes to it. */
function ItemsError({ place }: { place: ItemsPlace }) {
  const error = useShell((s) => s.pages?.itemsEditor?.[place]?.error);

  return <InlineError error={error} />;
}
