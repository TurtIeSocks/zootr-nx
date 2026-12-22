import { BackItem } from "@/shell/back-item";
import { bootNameIn, useBoots } from "@/stores/boots";
import { useRoute } from "@/stores/route";

/** The top of the sidebar inside an agent's run: the way back to Agent
 * runs, then its name. It has no page of its own to open. */
export function BootHeader() {
  return (
    <div className="mb-4 flex flex-col gap-2">
      <BackItem to={{ tab: "AgentRuns", boot: null }}>Agent runs</BackItem>
      <BootHere />
    </div>
  );
}

/** The agent's run's name, once read. */
function BootHere() {
  const boot = useRoute((s) => s.boot);
  const name = useBoots((s) => bootNameIn(s.rows, boot));

  if (!name) return null;

  return (
    <p className="line-clamp-2 px-2 font-semibold text-[13.5px] text-ink leading-5">
      {name}
      <small className="block font-normal text-ink-faint text-xs">
        Read-only
      </small>
    </p>
  );
}
