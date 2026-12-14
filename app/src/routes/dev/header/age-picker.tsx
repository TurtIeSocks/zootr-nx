import { commands } from "@/bindings";
import { Segmented } from "@/components/ui/segmented";
import { call } from "@/lib/api";
import { ageOf } from "@/routes/dev/areas";
import { send, useCanSend, useDev } from "@/stores/dev";

const AGES = [
  { id: "child", label: "Child" },
  { id: "adult", label: "Adult" },
] as const;

/** Link's age as the game says it. Picking the other one swaps it. */
export function AgePicker() {
  const child = useDev((s) => s.game.state?.child);

  const can = useCanSend();

  const age = ageOf(child);

  return (
    <Segmented
      aria-label="Age"
      options={AGES}
      value={age}
      disabled={!can || age === undefined}
      onValueChange={(id) => {
        if (id === age) return;
        void send("age", `switch to ${id}`, () => call(commands.devAge()));
      }}
    />
  );
}
