import { useEffect, useState } from "react";
import { commands, type RunRow } from "@/bindings";
import { call } from "@/lib/api";

/** "Built by v0.33.0": the app version that built the install on the run's
 * target, while it holds the run's seed. Nothing otherwise. */
export function BuiltBy({ row }: { row: RunRow }) {
  const [version, setVersion] = useState<string | null>(null);

  useEffect(() => {
    let live = true;
    call(commands.runBuiltBy(row.run.id))
      .catch(() => null)
      .then((v) => live && setVersion(v));
    return () => {
      live = false;
    };
  }, [row]);

  if (!version) return null;

  return <span>Built by v{version}</span>;
}
