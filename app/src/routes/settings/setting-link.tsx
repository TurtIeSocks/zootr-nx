import type { SettingDef } from "@/bindings";
import { revealSetting } from "@/lib/reveal";

/** Props for {@link SettingLink}. */
interface SettingLinkProps {
  def: SettingDef;
}

/** A setting's name in a caption, which jumps to its row. */
export function SettingLink({ def }: SettingLinkProps) {
  return (
    <button
      type="button"
      onClick={() => revealSetting(def)}
      className="cursor-pointer font-medium text-ink-muted underline-offset-2 hover:text-ink hover:underline focus-visible:underline focus-visible:outline-none"
    >
      {def.label}
    </button>
  );
}
