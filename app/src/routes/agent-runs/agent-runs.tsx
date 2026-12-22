import { useEffect } from "react";
import { LoadGate } from "@/components/load-gate";
import { Page, PageHeader } from "@/components/page-header";
import { BootRow } from "@/routes/agent-runs/boot-row";
import { load, useBoots } from "@/stores/boots";

/** Every game an agent started on this machine, newest first. Reads them on
 * open and whenever the window gets focus: agents start games outside the
 * app. */
export function AgentRuns() {
  useEffect(() => {
    const refresh = () => void load();
    refresh();
    window.addEventListener("focus", refresh);
    return () => window.removeEventListener("focus", refresh);
  }, []);

  return (
    <Page>
      <PageHeader
        title="Agent runs"
        description="Each game an agent started on this machine"
      />
      <Boots />
    </Page>
  );
}

/** The games, once they load. */
function Boots() {
  const rows = useBoots((s) => s.rows);
  const loaded = useBoots((s) => s.loaded);
  const error = useBoots((s) => s.error);

  return (
    <LoadGate loaded={loaded} error={error}>
      {rows.length === 0 ? (
        <p className="text-ink-muted text-sm">
          No agent has played on this machine yet
        </p>
      ) : (
        <div className="divide-y divide-line rounded-lg border border-line bg-surface p-1 shadow-xs">
          {rows.map((row) => (
            <BootRow key={row.id} row={row} />
          ))}
        </div>
      )}
    </LoadGate>
  );
}
