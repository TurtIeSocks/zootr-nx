import { create } from "zustand";
import { dotPath } from "zustand-dot";
import { errorParts } from "@/lib/api";
import { lineFor } from "@/lib/logs/lines";
import { useAppLog } from "@/stores/app-log";
import { go } from "@/stores/shell";
import { useUi } from "@/stores/ui";

/** What the Logs page and the sidebar share. Not saved: line numbers start
 * over each run. */
interface Attention {
  /** One past the newest line the Logs page has shown. */
  seen: number;
  /** A line to bring into view when the page draws, by `seq`. */
  reveal?: number;
}

export const useAttention = create<Attention>()(
  dotPath((): Attention => ({ seen: 0 })),
);

/** Whether an error line is newer than the Logs page last showed. */
export function useLogsDot() {
  const seen = useAttention((s) => s.seen);

  // The sidebar draws this on every page: it answers in the selector, so a
  // line that isn't a new error leaves it as it was.
  return useAppLog((s) =>
    s.lines.some((l) => l.level === "error" && l.seq >= seen),
  );
}

/** Opens Logs with the line a toast of `text` at `at` wrote in view,
 * showing the line's level and clearing the filter if they hide it. */
export function showInLogs(text: string, at = Date.now()) {
  const line = lineFor(useAppLog.getState().lines, errorParts(text).said, at);
  if (line) {
    useUi.setPath("logs.grep", "");
    useUi.setPath("logs.hidden", (h) => h.filter((l) => l !== line.level));
    useAttention.setPath("reveal", line.seq);
  }
  go({ section: "logs" });
}
