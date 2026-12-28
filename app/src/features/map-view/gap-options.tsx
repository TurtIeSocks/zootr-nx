import { Button } from "@/components/ui/button";
import { setPaint } from "@/features/map-view/paint-tool";
import { count } from "@/lib/format";
import { useShell } from "@/stores/shell";

/** What the gaps found come to, and their save. */
export function GapOptions() {
  return (
    <footer className="flex items-center gap-2">
      <Found />
      <Save />
    </footer>
  );
}

const useFound = () => useShell((s) => s.pages?.paint?.gaps?.length);

/** How many zones would grow. */
function Found() {
  const found = useFound();

  return (
    <span className="mr-auto tabular-nums">
      {found === undefined
        ? "Looking…"
        : found === 0
          ? "No gaps this wide"
          : `${count(found, "zone")} would grow`}
    </span>
  );
}

/** Saves them. */
function Save() {
  const busy = useShell((s) => s.pages?.paint?.savingAll) ?? false;

  const found = useFound();

  return (
    <Button
      size="sm"
      disabled={busy || !found}
      onClick={() => setPaint({ savingAll: true })}
    >
      {busy ? "Saving…" : "Close gaps"}
    </Button>
  );
}
