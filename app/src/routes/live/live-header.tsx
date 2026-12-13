import { cn } from "@/lib/utils";
import { type Column, ROW_GRID, useDivider } from "@/routes/live/use-columns";

/** The log's headings, with the column each resizes. */
const HEADINGS: [string, Column?][] = [
  ["Time", "time"],
  ["Name", "name"],
  ["Type", "type"],
  ["Change"],
];

/** The log's sticky heading row. */
export function LiveHeader() {
  return (
    <div
      data-header
      className={cn(
        ROW_GRID,
        "sticky top-0 z-10 border-line border-b bg-surface py-1.5 font-medium font-sans text-ink-faint",
      )}
    >
      {HEADINGS.map(([text, col]) => (
        <span key={text} className="relative min-w-0">
          <span className="block truncate">{text}</span>
          {col && <ColumnDivider col={col} />}
        </span>
      ))}
    </div>
  );
}

/** Props for {@link ColumnDivider}. */
interface ColumnDividerProps {
  col: Column;
}

/** The handle on a heading's right edge that resizes its column. */
function ColumnDivider({ col }: ColumnDividerProps) {
  return (
    <span
      {...useDivider(col)}
      className="absolute inset-y-0 -right-3 w-3 cursor-col-resize touch-none outline-none after:absolute after:inset-y-0 after:left-1/2 after:w-px after:-translate-x-1/2 after:bg-line-strong hover:after:w-0.5 hover:after:bg-primary focus-visible:after:w-0.5 focus-visible:after:bg-primary"
    />
  );
}
