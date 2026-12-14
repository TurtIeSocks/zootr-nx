import { Signpost } from "lucide-react";
import { type PropsWithChildren, useState } from "react";
import { commands } from "@/bindings";
import { QuestStepPicker } from "@/components/quest-step-picker";
import { Button } from "@/components/ui/button";
import { call } from "@/lib/api";
import { SAVED, stepOf, stepsOf } from "@/lib/quest-step";
import { DevCard } from "@/routes/dev/shared/cards";
import { FieldStar } from "@/routes/dev/shared/stars";
import { StarredNames } from "@/routes/dev/starred-names";
import { useDevValue } from "@/routes/dev/use-dev-value";
import { send, useCanSend, useDev } from "@/stores/dev";
import { useUi } from "@/stores/ui";

/** Moves a quest to a step through the game's quest system, as its own
 * scenes do, and shows what its saved copy holds. Set only writes the
 * save's copy, which the quest ignores. */
export function QuestStepCard() {
  // biome-ignore lint/plugin/subscriptionLands: Move writes it and Saved Copy reads it, apart in the card
  const [round, setRound] = useState(0);

  return (
    <DevCard
      title="Quest Step"
      icon={Signpost}
      meta="through the game's quest system"
    >
      <QuestField>
        <MoveButton onMoved={() => setRound((r) => r + 1)} />
      </QuestField>
      <StarredNames
        kind="quests"
        onPick={(challenge) =>
          useUi.setPath("dev.quest", { challenge, step: "" })
        }
      />
      <SavedCopy round={round} />
    </DevCard>
  );
}

/** The quest and its step, the starred quests suggested first, then what
 * acts on the pick. */
function QuestField({ children }: PropsWithChildren) {
  const quests = useDev((s) => s.options.quests);
  const [pick, setPick] = useUi.usePath("dev.quest");
  const starred = useUi((s) => s.dev.stars.quests);

  return (
    <QuestStepPicker
      quests={quests}
      value={pick}
      onChange={setPick}
      starred={starred}
      star={<FieldStar kind="quests" path="dev.quest.challenge" />}
    >
      {children}
    </QuestStepPicker>
  );
}

/** Sends the step, once a quest with steps is picked and the game can be
 * read. */
function MoveButton({ onMoved }: { onMoved: () => void }) {
  const quests = useDev((s) => s.options.quests);
  const step = useUi((s) => stepOf(quests, s.dev.quest));

  const can = useCanSend();

  return (
    <Button
      variant="secondary"
      disabled={!can || !step}
      onClick={async () => {
        const quest = useUi.getState().dev.quest.challenge.trim();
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

/** What the picked quest's saved `Step_` copy holds, once the pick names
 * a quest the game has. */
function SavedCopy({ round }: { round: number }) {
  const quests = useDev((s) => s.options.quests);
  const challenge = useUi((s) => s.dev.quest.challenge.trim());

  if (!stepsOf(quests, challenge)) return null;

  return (
    <dl className="mt-3 grid grid-cols-[auto_1fr] gap-x-4 text-[12.5px]">
      <dt className="text-ink-faint">Saved Copy</dt>
      <SavedValue name={`${SAVED}${challenge}`} round={round} />
    </dl>
  );
}

/** A saved copy's name and what it holds, read when the quest is picked
 * and after each Move (`round`). */
function SavedValue({ name, round }: { name: string; round: number }) {
  const read = useDevValue(name, round);

  const text = !read
    ? "…"
    : read.value
      ? (read.value.live ?? `${read.value.info.default ?? "—"} (default)`)
      : read.error;

  return (
    <dd className="type-mono truncate">
      {name} = {text}
    </dd>
  );
}
