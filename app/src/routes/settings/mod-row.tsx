import { open } from "@tauri-apps/plugin-dialog";
import { type Dispatch, type SetStateAction, use } from "react";
import { commands, type Overlay } from "@/bindings";
import { call } from "@/lib/api";
import { useRequest } from "@/lib/request";
import { useScope } from "@/lib/scope";
import { ListingsContext } from "@/routes/settings/listings-context";
import { ModCard } from "@/routes/settings/mod-card";
import { useChangeMods } from "@/routes/settings/use-change-mods";
import { saveDraft } from "@/stores/draft";

/** Props for {@link ModRow}. */
interface ModRowProps {
  /** The list as shown now, and which of it this card is. */
  mods: Overlay[];
  at: number;
  setShown: Dispatch<SetStateAction<Overlay[] | null>>;
}

/** One mod's card, with what it does when switched, removed, shown or
 * located. Subscribes to the load order's request, the scope and the
 * folders' listings. */
export function ModRow({ mods, at, setShown }: ModRowProps) {
  const { run } = useRequest();
  const scope = useScope();
  const change = useChangeMods(setShown);
  const { listed, shared } = use(ListingsContext);
  const mod = mods[at] as Overlay;
  return (
    <ModCard
      mod={mod}
      listed={listed[mod.path]}
      overlap={shared[at] ?? null}
      toggle={(on) => change(mods.map((m, j) => (j === at ? { ...m, on } : m)))}
      remove={() => change(mods.filter((_, j) => j !== at))}
      reveal={() => run(() => call(commands.revealMod(mod.path)))}
      locate={() =>
        run(async () => {
          const path = await open({ directory: true });
          if (!path || mods.some((m) => m.path === path)) return;
          await saveDraft(
            { overlays: mods.map((m, j) => (j === at ? { ...m, path } : m)) },
            scope,
          );
        })
      }
    />
  );
}
