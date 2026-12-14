import { useEffect } from "react";
import { commands } from "@/bindings";
import { call, message } from "@/lib/api";
import { useDev, type ValueRead } from "@/stores/dev";
import { useUi } from "@/stores/ui";

/** Loads `name` in the name field. */
export const load = (name: string) => useUi.setPath("dev.set.name", name);

/** What's typed in the name field, when the game could hold it: a name the
 * list has, or a `0x` hash. Otherwise nothing. */
function picked(names: string[], typed: string) {
  const name = typed.trim();
  return names.includes(name) || /^0x[0-9a-f]+$/i.test(name) ? name : "";
}

/** The picked name, or nothing while the field holds no name the game
 * could. It changes only when that does, not with each key. */
export function useValueName() {
  const names = useDev((s) => s.options.names);

  return useUi((s) => picked(names, s.dev.set.name));
}

/** Reads what the game holds for `name` (the picked one, unless given)
 * into the store, and fills the field with it. An answer for a name since
 * left is dropped, and a reread keeps the last one up meanwhile. */
export async function readValue(name = pickedNow()) {
  if (!name) return;
  const read: ValueRead = await call(commands.devValue(name)).then(
    (value) => ({ name, value }),
    (e) => ({ name, error: message(e) }),
  );
  if (pickedNow() !== name) return;
  useDev.setPath("valueRead", read);
  if (read.value)
    useDev.setPath(
      "gameValue",
      read.value.live ?? read.value.info.default ?? "",
    );
}

const pickedNow = () =>
  picked(useDev.getState().options.names, useUi.getState().dev.set.name);

/** Reads the picked name whenever it changes. Call once, from the tab. */
export function useValueReads() {
  const name = useValueName();

  useEffect(() => {
    void readValue(name);
  }, [name]);
}

/** One thing of the picked name's read, as `pick` takes it. Nothing of the
 * last name stays up while this one loads. */
export function useShown<T>(pick: (read: ValueRead | undefined) => T): T {
  const name = useValueName();

  return useDev((s) =>
    pick(s.valueRead?.name === name ? s.valueRead : undefined),
  );
}
