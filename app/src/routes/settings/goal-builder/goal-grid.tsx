import { useMemo } from "react";
import { commands, type Intent, type SettingDef } from "@/bindings";
import { InlineError } from "@/components/callout";
import { Spinner } from "@/components/load-gate";
import { ItemsEditor } from "@/features/items-editor";
import { call } from "@/lib/api";
import type { Settings } from "@/lib/config";
import { useLoad } from "@/lib/use-load";
import { draftNow, useDraft } from "@/stores/draft";
import type { GoalEdit } from "@/stores/moments-settings";
import { useShell } from "@/stores/shell";
import { openCard } from "./cards";
import { GroupStepper } from "./group-stepper";

/** Props for {@link GoalGrid}. */
interface GoalGridProps {
  def: SettingDef;
}

/** The open card's grid, once a card is open. */
const loadView = (
  key: { card: GoalEdit["card"]; settings: Settings } | undefined,
) =>
  key
    ? call(commands.goalView(key.card, key.settings))
    : Promise.resolve(undefined);

/** The open card on the starting inventory's grid, the bosses after it and
 * each group's stepper on its section. Subscribes to the card and the
 * draft's settings. */
export function GoalGrid({ def }: GoalGridProps) {
  const card = useShell((s) => s.settings?.goal?.[def.id]?.edit?.card);

  const settings = useDraft((s) => s.config.settings);

  const key = useMemo(() => card && { card, settings }, [card, settings]);

  const view = useLoad(loadView, key, true);

  if (view.status === "error") return <InlineError error={view.error} />;

  if (view.status === "loading" || !view.data) return <Spinner />;

  const { items, steps } = view.data;

  return (
    <ItemsEditor
      place="goal"
      view={items}
      locks={items.bars}
      onClick={async (at: number, intent: Intent) => {
        const edit = useShell.getState().settings?.goal?.[def.id]?.edit;
        if (!edit) return;
        const next = await call(
          commands.goalClick(edit.card, at, intent, draftNow().settings),
        );
        openCard(def, { ...edit, card: next });
      }}
      header={(section) =>
        steps
          .filter((step) => step.section === section)
          .map((step) => (
            <GroupStepper key={step.group} def={def} step={step} />
          ))
      }
    />
  );
}
