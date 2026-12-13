import { GiveCard } from "@/routes/dev/give-tab/give-card";
import { QuestStepCard } from "@/routes/dev/give-tab/quest-step-card";

/** Gives an item, and moves a quest to a step. */
export function GiveTab() {
  return (
    <div className="flex flex-col gap-2.5">
      <GiveCard />
      <QuestStepCard />
    </div>
  );
}
