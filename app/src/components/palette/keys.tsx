import { Fragment } from "react";
import type { PaletteKey } from "./palette.types";

/** What each key does. */
export function Keys({
  keys,
  runLabel,
}: {
  keys: PaletteKey[];
  runLabel: string;
}) {
  const kbd =
    "rounded-xs border border-line-strong px-1 font-sans text-[11px] text-ink-muted";
  const all = [
    { keys: ["↑", "↓"], label: "move" },
    { keys: ["↵"], label: runLabel },
    ...keys,
  ];

  return (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-1 border-line border-t px-3 py-2 text-[12px] text-ink-faint">
      {all.map((k) => (
        <span key={k.label}>
          {k.keys.map((key) => (
            <Fragment key={key}>
              <kbd className={kbd}>{key}</kbd>{" "}
            </Fragment>
          ))}
          {k.label}
        </span>
      ))}
      <span className="ml-auto">
        <kbd className={kbd}>esc</kbd> close
      </span>
    </div>
  );
}
