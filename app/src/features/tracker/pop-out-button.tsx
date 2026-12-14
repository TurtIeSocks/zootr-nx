import { ExternalLink } from "lucide-react";
import { commands, type Section } from "@/bindings";
import { GhostIconButton } from "@/components/buttons/ghost";
import { call } from "@/lib/api";
import { TITLES } from "@/lib/items/layout";
import { useRequestState } from "@/lib/request";

/** Opens the section in a window of its own, one request at a time. */
export function PopOutButton({ section }: { section: Section }) {
  const pop = useRequestState();

  return (
    <GhostIconButton
      aria-label={`Pop out ${TITLES[section]}`}
      disabled={pop.busy}
      onClick={() => pop.run(() => call(commands.itemsPopOut(section)))}
    >
      <ExternalLink />
    </GhostIconButton>
  );
}
