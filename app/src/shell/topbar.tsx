import { MAC } from "@/lib/platform";
import { Breadcrumb } from "@/shell/breadcrumb";
import { FindButton } from "@/shell/find-button";
import { OverlaysButton } from "@/shell/overlays-button";

/** The content's drag band, as tall as the title bar: the breadcrumb, and
 * the search at the trailing edge, after the Overlays menu where no menu
 * bar has it. */
export function Topbar() {
  return (
    <div
      data-tauri-drag-region
      className="flex h-(--titlebar) shrink-0 items-center gap-2 pr-3 pl-6"
    >
      <Breadcrumb />
      {!MAC && <OverlaysButton />}
      <FindButton />
    </div>
  );
}
