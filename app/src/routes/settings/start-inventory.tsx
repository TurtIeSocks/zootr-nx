import { useMemo } from "react";
import {
  commands,
  type Intent,
  type SettingDef,
  type StartInventory as Start,
} from "@/bindings";
import { AllNone } from "@/components/checklist";
import { Spinner } from "@/components/load-gate";
import { DumpError } from "@/components/needs-dump";
import { ItemsEditor } from "@/features/items-editor";
import { call } from "@/lib/api";
import type { Settings } from "@/lib/config";
import {
  sameStart,
  startForcers,
  startGivers,
  startOf,
  withForced,
} from "@/lib/settings";
import { useLoad } from "@/lib/use-load";
import { LockedBy } from "@/routes/settings/locked-by";
import { useConfig } from "@/stores/config";
import { changeDraft, draftNow, useDraft } from "@/stores/draft";

/** Props for {@link StartInventory}. */
export interface StartInventoryProps {
  def: SettingDef;
}

/** What the grid loads: the start, the words each giver gives, and the
 * settings, whose bags change what it can hold. */
interface Load {
  start: Start;
  given: string[][];
  settings: Settings;
}

const loadItems = ({ start, given, settings }: Load) =>
  call(commands.startItems(start, given, settings));

/** `start` with the arsenal (all of Link's gear) added, less what
 * `settings` keep out. */
const withArsenal = ({ start, settings }: Omit<Load, "given">) =>
  call(commands.startArsenal(start, settings));

/** What every new game holds whatever the settings, shown held and
 * locked like a setting's gift: Link can't start without his tunic. */
const NEW_GAME = { name: "every new game", words: ["kokiri-tunic"] };

/** Each setting that gives items, then {@link NEW_GAME}. */
const giversOf = (schema: SettingDef[], settings: Settings) => [
  ...startGivers(schema, settings),
  NEW_GAME,
];

/** What All and None say when they'd change nothing, and what each does. */
const ALREADY = (on: boolean) =>
  on
    ? "Link already starts with the full arsenal"
    : "Link already starts empty";
const TIP = (on: boolean) =>
  on
    ? "Every piece of gear at its top tier, full ammo, every song, every trade item and twenty hearts"
    : "Start with nothing";

/** The settings as they stand now, read at the moment of a change. */
const now = () => draftNow().settings;

/** Saves `next` as `def`'s value, or unsets it at the default. Emptied, it
 * saves `{}`, since unset is the default. */
const saveStart = async (def: SettingDef, next: Start) => {
  const kept =
    def.kind.type === "inventory" && sameStart(next, def.kind.default);
  await changeDraft({ [def.id]: kept ? undefined : next });
};

/** The starting inventory as the Save page's grid, on a new game, with
 * cells of its own for heart containers and rupees. Each click saves the
 * setting. What a choice's pick gives shows
 * held, with the choice named under the grid. What a setting gives by its
 * own path shows held and locked, naming the setting, and stays out of the
 * setting's count. */
export function StartInventory({ def }: StartInventoryProps) {
  const settings = useDraft((s) => s.config.settings);
  const schema = useConfig((s) => s.schema);
  const value = settings[def.id];
  const forcers = useMemo(
    () => startForcers(schema, settings),
    [schema, settings],
  );
  const givers = useMemo(() => giversOf(schema, settings), [schema, settings]);
  /** The setting's own words, without what other settings force. */
  const start = useMemo(
    () => startOf(def, value === undefined ? {} : { [def.id]: value }),
    [def, value],
  );
  const load = useMemo(
    () => ({
      start: withForced(
        start,
        forcers.flatMap((f) => f.words),
      ),
      given: givers.map((g) => g.words),
      settings,
    }),
    [start, forcers, givers, settings],
  );
  const view = useLoad(loadItems, load, true);
  if (view.status === "error") return <DumpError error={view.error} />;
  if (view.status === "loading") {
    return <Spinner />;
  }
  return (
    <div className="flex flex-col gap-1">
      <InventoryAllNone def={def} />
      <ItemsEditor
        view={view.data}
        locks={[...givers.map((g) => `From ${g.name}`), ...view.data.bars]}
        onClick={async (at: number, intent: Intent) => {
          const current = now();
          await saveStart(
            def,
            await call(
              commands.startClick(startOf(def, current), at, intent, current),
            ),
          );
        }}
      />
      {forcers.map(({ def: f }) => (
        <LockedBy key={f.id} parent={f} />
      ))}
    </div>
  );
}

/** The grid's All and None. Subscribes to the draft's settings, and loads
 * what the full arsenal would be, to say whether All would change any. */
function InventoryAllNone({ def }: StartInventoryProps) {
  const settings = useDraft((s) => s.config.settings);
  const value = settings[def.id];
  const start = useMemo(
    () => startOf(def, value === undefined ? {} : { [def.id]: value }),
    [def, value],
  );
  const arming = useMemo(() => ({ start, settings }), [start, settings]);
  const armed = useLoad(withArsenal, arming);
  return (
    <AllNone
      of={def.label}
      would={(on) =>
        on
          ? armed.status !== "ok" || !sameStart(armed.data, start)
          : Object.keys(start).length > 0
      }
      onPick={async (on) =>
        saveStart(
          def,
          on
            ? await withArsenal({
                start: startOf(def, now()),
                settings: now(),
              })
            : {},
        )
      }
      already={ALREADY}
      tip={TIP}
      className="pl-0"
    />
  );
}
