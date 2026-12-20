import { Button } from "@/components/ui/button";
import { usePanelStore } from "@/features/map-view/panel-store";

/** Selects a part's checks at once, for the Selection card. */
export function SelectAll({ hashes }: { hashes: string[] }) {
  const store = usePanelStore();

  return (
    <li>
      <Button
        size="sm"
        variant="secondary"
        className="mt-1 h-6 px-2 text-xs"
        onClick={() => store.getState().select(hashes, false)}
      >
        Select all here
      </Button>
    </li>
  );
}
