import { useEffect, useMemo, useState } from "react";
import { commands, type SharedBuild } from "@/bindings";
import { isShareCode } from "@/lib/format";

/** What a seed box holds, as far as it can be told: nothing, a seed
 * number, a share string being read or read, or something that is neither. */
export type SeedRead =
  | { kind: "empty" }
  | { kind: "number"; seed: string }
  | { kind: "reading" }
  | { kind: "code"; shared: SharedBuild }
  | { kind: "bad"; error: string };

/** Whether the box holds a seed that can be built. */
export const seedReady = (read: SeedRead) =>
  read.kind === "number" || read.kind === "code";

/** What `text` is: a number as it stands, a share string read by the
 * backend (the read of an older one is dropped when the text moves on). */
export function useSeedRead(text: string): SeedRead {
  const trimmed = text.trim();
  const code = isShareCode(trimmed) ? trimmed : "";
  const [read, setRead] = useState<{
    code: string;
    result: Extract<SeedRead, { kind: "code" | "bad" }>;
  }>();
  useEffect(() => {
    if (!code) return;
    let current = true;
    void commands.shareSettings(code).then((r) => {
      if (!current) return;
      setRead({
        code,
        result:
          r.status === "ok"
            ? { kind: "code", shared: r.data }
            : { kind: "bad", error: r.error },
      });
    });
    return () => {
      current = false;
    };
  }, [code]);
  // Kept between renders, so a box that didn't change doesn't redraw what
  // reads it.
  return useMemo((): SeedRead => {
    if (!trimmed) return { kind: "empty" };
    if (code) return read?.code === code ? read.result : { kind: "reading" };
    if (/^\d+$/.test(trimmed)) return { kind: "number", seed: trimmed };
    return { kind: "bad", error: "A seed is a whole number or a share string" };
  }, [trimmed, code, read]);
}
