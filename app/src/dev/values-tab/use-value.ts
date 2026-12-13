import { useEffect, useState } from "react";
import { useDevValue } from "@/dev/use-dev-value";
import { useDev } from "@/stores/dev";
import { useUi } from "@/stores/ui";

/** Loads `name` in the name field. */
export const load = (name: string) => useUi.setPath("dev.set.name", name);

/** A name the game could hold: one the list has, or a `0x` hash. */
function isName(names: string[], name: string) {
  return names.includes(name) || /^0x[0-9a-f]+$/i.test(name);
}

/** What the picked name is and holds, reread when the name changes or
 * `again` is called. Each read fills the field with what it holds. */
export function useValue() {
  const unsafeName = useUi((s) => s.dev.set.name);
  const names = useDev((s) => s.options.names);

  const name = isName(names, unsafeName.trim()) ? unsafeName.trim() : "";

  const [round, setRound] = useState(0);
  const shown = useDevValue(name, round);

  useEffect(() => {
    if (shown?.value)
      useDev.setPath(
        "gameValue",
        shown.value.live ?? shown.value.info.default ?? "",
      );
  }, [shown]);

  // Nothing of the last name stays up while this one loads.
  return {
    ...shown,
    name,
    again: () => setRound((r) => r + 1),
  };
}
