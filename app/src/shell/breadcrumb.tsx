import { ChevronRight } from "lucide-react";
import { Fragment } from "react";
import { useTrail } from "@/lib/trail";
import { go } from "@/stores/shell";

/** The breadcrumb of the page showing. It reads the trail, so a page
 * change draws it alone. */
export function Breadcrumb() {
  const trail = useTrail();

  return (
    <ol
      aria-label="Breadcrumb"
      data-tauri-drag-region
      className="mr-auto flex min-w-0 items-center gap-1.5 text-[13px] text-ink-faint"
    >
      {trail.map((c, i) => (
        <Fragment key={trail.slice(0, i + 1).join("/")}>
          {i > 0 && <ChevronRight aria-hidden className="size-3.5 shrink-0" />}
          <li
            aria-current={c.place ? undefined : "page"}
            data-tauri-drag-region
            className="flex min-w-0"
          >
            {c.place ? (
              <button
                type="button"
                onClick={() => c.place && go(c.place)}
                className="-mx-1 cursor-pointer truncate rounded-xs px-1 py-0.5 transition-colors duration-(--duration-fast) ease-out hover:bg-surface-hover hover:text-ink"
              >
                {c.label}
              </button>
            ) : (
              <span className="truncate font-medium text-ink">{c.label}</span>
            )}
          </li>
        </Fragment>
      ))}
    </ol>
  );
}
