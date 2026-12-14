import { TriangleAlert } from "lucide-react";
import { commands } from "@/bindings";
import { Callout } from "@/components/callout";
import { linkClass } from "@/components/styles";
import { call } from "@/lib/api";
import { useBusy, useRun } from "@/lib/request";
import { refresh } from "@/stores/seeds";

/** A target whose last run crashed, which starts its next run with the
 * hook off, and the button that turns it back on. */
export function HookOffNote({ name }: { name: string }) {
  return (
    <Callout tone="gold" icon={TriangleAlert} action={<TurnOn name={name} />}>
      {name}'s last run crashed, so its next start runs without the hook: no
      Randomizer tab and no dev panel.
    </Callout>
  );
}

/** The button that turns `name`'s hook back on. Subscribes to the page's
 * request, which it disables itself for while it runs. */
function TurnOn({ name }: { name: string }) {
  const busy = useBusy();
  const run = useRun();

  const turnOn = () =>
    run(async () => {
      await call(commands.turnHookOn(name));
      await refresh();
    });

  return (
    <button
      type="button"
      className={linkClass}
      disabled={busy}
      onClick={() => void turnOn()}
    >
      Turn the hook back on
    </button>
  );
}
