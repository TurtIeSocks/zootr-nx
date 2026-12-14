import { Link2 } from "lucide-react";
import type { SettingDef } from "@/bindings";
import { Hint } from "@/routes/settings/hint";
import { SettingLink } from "@/routes/settings/setting-link";

/** Props for {@link LockedBy}. */
export interface LockedByProps {
  /** The setting that forces this one on. */
  parent: SettingDef;
  /** The option it forces, for a choice. */
  pick?: string;
}

/** "On because of Parent", or "Pick because of Parent" for a choice, under
 * a locked setting. */
export function LockedBy({ parent, pick }: LockedByProps) {
  return (
    <Hint icon={Link2}>
      {pick ?? "On"} because of <SettingLink def={parent} />
    </Hint>
  );
}
