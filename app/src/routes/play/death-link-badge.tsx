import { Skull } from "lucide-react";
import { Tip } from "@/components/tip";
import { Badge } from "@/components/ui/badge";

/** The DeathLink mark, for a slot that plays it. */
export function DeathLinkBadge() {
  return (
    <Tip focusable tip="Your deaths reach the others, and theirs reach you">
      <Badge variant="danger" shape="square">
        <Skull />
        DeathLink
      </Badge>
    </Tip>
  );
}
