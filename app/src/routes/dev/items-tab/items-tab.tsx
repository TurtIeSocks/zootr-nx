import { ItemsEditor } from "@/features/items-editor";
import { clickCell, useGridReads } from "@/routes/dev/items-tab/use-grid";
import { MapGate } from "@/routes/dev/shared/actors";
import { useDev } from "@/stores/dev";

/** What Link holds in the game, as the Save page's grid, dungeon items
 * included. A click goes up a tier, a right click or Backspace down, and
 * writes the game at once. */
export function ItemsTab() {
  return (
    <MapGate>
      <Grid />
    </MapGate>
  );
}

/** The grid once read, or why it isn't. Reads it while it shows. */
function Grid() {
  const status = useDev((s) => s.grid.status);

  useGridReads();

  if (status === "loading")
    return <p className="text-ink-faint text-xs">Reading the items…</p>;

  if (status === "error") return <GridError />;

  return <GridView />;
}

/** Why the grid couldn't be read. */
function GridError() {
  const error = useDev((s) => (s.grid.status === "error" ? s.grid.error : ""));

  return <p className="text-danger-ink text-xs">{error}</p>;
}

/** The grid itself, each click written to the game. */
function GridView() {
  const view = useDev((s) => (s.grid.status === "ok" ? s.grid.view : null));

  if (!view) return null;

  return <ItemsEditor place="dev" view={view} onClick={clickCell} stacked />;
}
