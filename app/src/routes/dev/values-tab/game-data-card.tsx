import { RefreshCw, Variable } from "lucide-react";
import { commands, type DevValue, type Info } from "@/bindings";
import { linkClass } from "@/components/styles";
import { Button } from "@/components/ui/button";
import { ValueInput } from "@/components/value-input";
import { call } from "@/lib/api";
import { SAVED, stepsOf } from "@/lib/quest-step";
import { RECENT_VALUES } from "@/routes/dev/requests";
import { DevCard } from "@/routes/dev/shared/cards";
import { FieldStar, StarredField } from "@/routes/dev/shared/stars";
import { StarredNames } from "@/routes/dev/starred-names";
import { CommonMenu } from "@/routes/dev/values-tab/common-menu";
import {
  load,
  readValue,
  useShown,
  useValueName,
} from "@/routes/dev/values-tab/use-value";
import { send, useCanSend, useDev } from "@/stores/dev";
import { remember, useUi } from "@/stores/ui";

/** The name field, then what the picked name is and holds, a field for
 * its type, and Set. Or why it couldn't be read. */
export function GameDataCard() {
  return (
    <DevCard
      title="GameData"
      icon={Variable}
      action={<CommonMenu kind="values" onPick={load} />}
    >
      <div className="flex gap-1.5">
        <StarredField label="GameData Name" kind="values" path="dev.set.name" />
        <FieldStar kind="values" path="dev.set.name" />
      </div>
      <StarredNames kind="values" onPick={load} />
      <ReadError />
      <ShownValue />
    </DevCard>
  );
}

/** Why the picked name couldn't be read. */
function ReadError() {
  const error = useShown((read) => read?.error);

  if (!error) return null;

  return <p className="mt-2 text-danger-ink text-xs">{error}</p>;
}

/** What the picked name is and holds, then a field for its type, Read
 * again and Set, unless it's a formula. */
function ShownValue() {
  const value = useShown((read) => read?.value);

  if (!value) return null;

  return (
    <>
      <dl className="mt-3 grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-[12.5px]">
        <dt className="text-ink-faint">Type</dt>
        <dd className="type-mono">{value.info.kind}</dd>
        {!value.expr && (
          <>
            <dt className="text-ink-faint">Default</dt>
            <dd className="type-mono break-all">{value.info.default ?? "—"}</dd>
            <dt className="text-ink-faint">Game Holds</dt>
            <dd className="type-mono break-all">{value.live ?? "—"}</dd>
          </>
        )}
      </dl>
      {!value.expr && (
        <>
          <div className="mt-3 flex items-start gap-1.5">
            <ValueField info={value.info} />
            <Button
              size="icon"
              variant="ghost"
              aria-label="Read again"
              onClick={() => void readValue()}
            >
              <RefreshCw />
            </Button>
            {value.info.input !== "read" && <SetValueButton />}
          </div>
          {origin(value) && (
            <p className="mt-1.5 text-ink-faint text-xs">{origin(value)}</p>
          )}
          <SavedStep />
        </>
      )}
    </>
  );
}

/** For a quest's saved step: a note that writing it leaves the quest
 * where it was, and a way to move the quest itself in Give. */
function SavedStep() {
  const quests = useDev((s) => s.options.quests);

  const name = useValueName();

  const challenge = name.startsWith(SAVED) ? name.slice(SAVED.length) : "";

  if (!stepsOf(quests, challenge)) return null;

  return (
    <p className="mt-1.5 text-ink-faint text-xs">
      The save's copy of {challenge}: setting it leaves the quest where it was.{" "}
      <button
        type="button"
        className={linkClass}
        onClick={() => {
          useUi.setPath("dev.quest", {
            challenge,
            step: useDev.getPath("gameValue"),
          });
        }}
      >
        Move the Quest
      </button>
    </p>
  );
}

/** Writes the field to the picked name, then reads it back either way. A
 * write that works heads Recent. */
function SetValueButton() {
  const can = useCanSend();

  return (
    <Button
      disabled={!can}
      onClick={() => {
        const name = useUi.getPath("dev.set.name").trim();
        const value = useDev.getPath("gameValue");
        void send("set", `set ${name}`, async () => {
          try {
            const said = await call(commands.devSet(name, value));
            useUi.setPath("dev.recent.values", (r) =>
              remember(
                r,
                { name, value },
                RECENT_VALUES,
                (a, b) => a.name === b.name,
              ),
            );
            return said;
          } finally {
            void readValue();
          }
        });
      }}
    >
      Set
    </Button>
  );
}

/** The field for a value's type, holding the picked value. */
function ValueField({ info }: { info: Info }) {
  const [value, setValue] = useDev.usePath("gameValue");

  return <ValueInput info={info} value={value} onChange={setValue} />;
}

/** Where the shown value came from, when it isn't the game's. */
function origin({ game, live }: DevValue) {
  if (live !== null) return undefined;
  return game
    ? "The game doesn't hold this value, showing the default"
    : "The game isn't running, showing the default";
}
