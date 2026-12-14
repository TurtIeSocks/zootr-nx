import { Formula } from "@/routes/dev/values-tab/formula";
import { GameDataCard } from "@/routes/dev/values-tab/game-data-card";
import { QuestStepCard } from "@/routes/dev/values-tab/quest-step-card";
import { RecentValues } from "@/routes/dev/values-tab/recent-values";
import { useShown, useValueReads } from "@/routes/dev/values-tab/use-value";

/** Reads a GameData value by name and writes it back, shows how a formula
 * is worked out, loads a name set lately, and moves a quest to a step. */
export function ValuesTab() {
  useValueReads();

  return (
    <div className="flex flex-col gap-2.5">
      <GameDataCard />
      <ShownFormula />
      <RecentValues />
      <QuestStepCard />
    </div>
  );
}

/** How the picked name is worked out, when it's a formula. */
function ShownFormula() {
  const expr = useShown((read) => read?.value?.expr);

  if (!expr) return null;

  return <Formula expr={expr} />;
}
