import { Signpost } from "lucide-react";
import { useState } from "react";
import { commands } from "@/bindings";
import { QuestStepPicker } from "@/components/quest-step-picker";
import { Button } from "@/components/ui/button";
import { DevCard } from "@/dev/shared/cards";
import { FieldStar } from "@/dev/shared/stars";
import { StarredNames } from "@/dev/starred-names";
import { useStars } from "@/dev/stars";
import { useDevValue } from "@/dev/use-dev-value";
import { call } from "@/lib/api";
import { SAVED, stepOf, stepsOf } from "@/lib/quest-step";
import { send, useCanSend, useDev } from "@/stores/dev";
import { useUi } from "@/stores/ui";

/** Moves a quest to a step through the game's quest system, as its own
 * scenes do, and shows what its saved copy holds. Set only writes the
 * save's copy, which the quest ignores. */
export function QuestStepCard() {
  const quests = useDev((s) => s.options.quests);
  const [pick, setPick] = useUi.usePath("dev.quest");
  const challenge = stepsOf(quests, pick.challenge.trim())
    ? pick.challenge.trim()
    : "";
  const [round, setRound] = useState(0);
  const starred = useStars("quests");

  return (
    <DevCard
      title="Quest Step"
      icon={Signpost}
      meta="through the game's quest system"
    >
      <QuestStepPicker
        quests={quests}
        value={pick}
        onChange={setPick}
        starred={starred.list}
        star={
          <FieldStar
            kind="quests"
            value={pick.challenge}
            names={Object.keys(quests)}
          />
        }
      >
        <MoveButton onMoved={() => setRound((r) => r + 1)} />
      </QuestStepPicker>
      <StarredNames
        kind="quests"
        onPick={(challenge) => setPick({ challenge, step: "" })}
      />
      {challenge && <SavedCopy challenge={challenge} round={round} />}
    </DevCard>
  );
}

/** Sends the step, once a quest with steps is picked and the game can be
 * read. */
function MoveButton({ onMoved }: { onMoved: () => void }) {
  const quests = useDev((s) => s.options.quests);
  const pick = useUi((s) => s.dev.quest);
  const can = useCanSend();
  const step = stepOf(quests, pick);
  const quest = pick.challenge.trim();

  return (
    <Button
      variant="secondary"
      disabled={!can || !step}
      onClick={async () => {
        await send("step", `move ${quest} to ${step}`, () =>
          call(commands.devStep(quest, step)),
        );
        onMoved();
      }}
    >
      Move
    </Button>
  );
}

/** What the quest's saved `Step_` copy holds, read when the quest is
 * picked and after each Move. */
function SavedCopy({ challenge, round }: { challenge: string; round: number }) {
  const name = `${SAVED}${challenge}`;
  const read = useDevValue(name, round);
  const text = !read
    ? "…"
    : read.value
      ? (read.value.live ?? `${read.value.info.default ?? "—"} (default)`)
      : read.error;

  return (
    <dl className="mt-3 grid grid-cols-[auto_1fr] gap-x-4 text-[12.5px]">
      <dt className="text-ink-faint">Saved Copy</dt>
      <dd className="type-mono truncate">
        {name} = {text}
      </dd>
    </dl>
  );
}
