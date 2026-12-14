import { RefreshCw } from "lucide-react";
import { useCheck } from "@/features/update";
import { ago } from "@/lib/format";
import { cn } from "@/lib/utils";
import { Item } from "@/shell/item";
import { useUpdate } from "@/stores/update";

/** Checks now, and says when it last did, or what it found. */
export function CheckItem() {
  const checked = useUpdate((s) => s.checked);

  const { checking, said, run } = useCheck();

  return (
    <Item
      icon={
        <RefreshCw aria-hidden className={cn(checking && "animate-spin")} />
      }
      hint={
        checking ? "Checking…" : (said ?? (checked ? ago(checked) : undefined))
      }
      why={checking && "Checking"}
      onClick={() => void run()}
    >
      Check for updates
    </Item>
  );
}
