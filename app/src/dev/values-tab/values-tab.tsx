import { Formula } from "@/dev/values-tab/formula";
import { GameDataCard } from "@/dev/values-tab/game-data-card";
import { RecentValues } from "@/dev/values-tab/recent-values";
import { useValue } from "@/dev/values-tab/use-value";

/** Reads a GameData value by name and writes it back, shows how a formula
 * is worked out, and loads a name set lately. */
export function ValuesTab() {
  const value = useValue();
  return (
    <div className="flex flex-col gap-2.5">
      <GameDataCard value={value} />
      {value.value?.expr && <Formula expr={value.value.expr} />}
      <RecentValues />
    </div>
  );
}
