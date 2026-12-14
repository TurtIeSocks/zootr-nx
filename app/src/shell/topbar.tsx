import { Breadcrumb } from "@/shell/breadcrumb";
import { FindButton } from "@/shell/find-button";

/** The content's drag band, as tall as the title bar: the breadcrumb, and
 * the search alone at the trailing edge. */
export function Topbar() {
  return (
    <div
      data-tauri-drag-region
      className="flex h-(--titlebar) shrink-0 items-center gap-2 pr-3 pl-6"
    >
      <Breadcrumb />
      <FindButton />
    </div>
  );
}
