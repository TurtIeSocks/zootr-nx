import { Layers } from "lucide-react";
import { commands } from "@/bindings";
import { call, message } from "@/lib/api";

const open = () =>
  call(commands.overlaysMenu()).catch((e) =>
    console.error(`Couldn't open the Overlays menu: ${message(e)}`),
  );

/** Opens the Overlays menu, the way to every overlay while none shows. On
 * the Mac it's in the menu bar instead. */
export function OverlaysButton() {
  return (
    <button
      type="button"
      aria-haspopup="menu"
      onClick={() => void open()}
      className="flex h-(--control-sm) shrink-0 cursor-pointer items-center gap-2 rounded-sm border border-control-border bg-surface px-2.5 text-[12.5px] text-ink-faint transition-colors duration-(--duration-fast) ease-out hover:border-line-strong hover:bg-surface-hover hover:text-ink-muted"
    >
      <Layers aria-hidden className="size-3.5" />
      Overlays
    </button>
  );
}
