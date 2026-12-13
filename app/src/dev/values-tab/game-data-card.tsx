import { RefreshCw, Variable } from "lucide-react";
import { commands, type DevValue, type Info } from "@/bindings";
import { NameField } from "@/components/name-field";
import { linkClass } from "@/components/styles";
import { Button } from "@/components/ui/button";
import { ValueInput } from "@/components/value-input";
import { openTab } from "@/dev/nav";
import { RECENT_VALUES } from "@/dev/requests";
import { DevCard } from "@/dev/shared/cards";
import { FieldStar } from "@/dev/shared/stars";
import { StarredNames } from "@/dev/starred-names";
import { useStars } from "@/dev/stars";
import { load, type useValue } from "@/dev/values-tab/use-value";
import { call } from "@/lib/api";
import { SAVED, stepsOf } from "@/lib/quest-step";
import { send, useCanSend, useDev } from "@/stores/dev";
import { remember, useUi } from "@/stores/ui";

type Shown = ReturnType<typeof useValue>;

/** The name field, then what the picked name is and holds, a field for
 * its type, and Set. Or why it couldn't be read. */
export function GameDataCard({ value: shown }: { value: Shown }) {
  const { name, value, error, again } = shown;
  const writable = value && !value.expr && value.info.input !== "read";

  return (
    <DevCard title="GameData" icon={Variable}>
      <ValueSelect />
      {error && <p className="mt-2 text-danger-ink text-xs">{error}</p>}
      {value && (
        <dl className="mt-3 grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-[12.5px]">
          <dt className="text-ink-faint">Type</dt>
          <dd className="type-mono">{value.info.kind}</dd>
          {!value.expr && (
            <>
              <dt className="text-ink-faint">Default</dt>
              <dd className="type-mono break-all">
                {value.info.default ?? "—"}
              </dd>
              <dt className="text-ink-faint">Game Holds</dt>
              <dd className="type-mono break-all">{value.live ?? "—"}</dd>
            </>
          )}
        </dl>
      )}
      {value && !value.expr && (
        <>
          <div className="mt-3 flex items-start gap-1.5">
            <ValueField info={value.info} />
            <Button
              size="icon"
              variant="ghost"
              aria-label="Read again"
              onClick={again}
            >
              <RefreshCw />
            </Button>
            {writable && <SetValueButton again={again} />}
          </div>
          {origin(value) && (
            <p className="mt-1.5 text-ink-faint text-xs">{origin(value)}</p>
          )}
          {name && <SavedStep name={name} />}
        </>
      )}
    </DevCard>
  );
}

/** For a quest's saved step: a note that writing it leaves the quest
 * where it was, and a way to move the quest itself in Give. */
function SavedStep({ name }: { name: string }) {
  const quests = useDev((s) => s.options.quests);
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
          openTab("give");
        }}
      >
        Move the Quest
      </button>
    </p>
  );
}

/** Writes the field to the picked name, then reads it back either way. A
 * write that works heads Recent. */
function SetValueButton({ again }: { again: () => void }) {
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
            again();
          }
        });
      }}
    >
      Set
    </Button>
  );
}

/** The GameData name to read, suggested from the game's names. */
function ValueSelect() {
  const names = useDev((s) => s.options.names);
  const [name, setName] = useUi.usePath("dev.set.name");
  const stars = useStars("values");

  return (
    <>
      <div className="flex gap-1.5">
        <NameField
          label="GameData Name"
          names={names}
          value={name}
          onChange={setName}
          first={stars.list}
        />
        <FieldStar kind="values" value={name} names={names} />
      </div>
      <StarredNames kind="values" onPick={load} />
    </>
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
