import type { SettingDef } from "@/bindings";
import { Segmented } from "@/components/ui/segmented";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { useRun } from "@/lib/request";
import { controlId, labelId, useLockedBy, useUnmet } from "@/lib/setting";
import {
  chosen,
  controlFor,
  forcedPick,
  isOn,
  numberOf,
  switchedOn,
} from "@/lib/settings";
import { GoalControl } from "@/routes/settings/goal-control";
import { NumberControl } from "@/routes/settings/number-control";
import { changeDraft, useDraft } from "@/stores/draft";

/** Props for {@link SettingControl}. */
interface SettingControlProps {
  def: SettingDef;
}

/** The one place a setting's kind becomes its control: a switch, options in
 * place, a select, or a slider with a number box. */
export function SettingControl({ def }: SettingControlProps) {
  const run = useRun();
  const on = useDraft((s) => isOn(def, s.config.settings, s.schema));
  const value = useDraft((s) => chosen(def, s.config.settings)?.id);
  const locked = useLockedBy(def) !== undefined;
  const forced = useDraft(
    (s) => forcedPick(def, s.config.settings, s.schema)?.id,
  );
  const off = useUnmet(def) !== undefined;
  const number = useDraft((s) => numberOf(def, s.config.settings));

  // Unmet, a setting does nothing, so it shows off (no pick for a choice)
  // while its stored value waits for the setting it needs. Forced, it
  // shows the forced pick.
  const shown = forced ?? (off ? undefined : value);

  const set = (value: boolean | number | string) =>
    run(() => changeDraft({ [def.id]: value }));
  const { kind } = def;

  if (kind.type === "toggle") {
    return (
      <Switch
        id={controlId(def)}
        checked={on && !off}
        disabled={locked || off}
        onCheckedChange={set}
      />
    );
  }

  // The starting inventory's grid draws on its own, on the group page.
  if (kind.type === "inventory") return null;

  if (kind.type === "goal") {
    return <GoalControl def={def} disabled={off || locked} onCommit={set} />;
  }

  if (kind.type === "number") {
    return (
      <NumberControl
        def={def}
        kind={kind}
        value={number ?? kind.default}
        disabled={off || locked}
        onCommit={set}
      />
    );
  }

  const control = controlFor(kind);

  if (control === "switch") {
    const base = kind.off ?? "";
    const turned = switchedOn(kind)?.id ?? "";
    return (
      <Switch
        id={controlId(def)}
        checked={shown !== undefined && shown !== base}
        disabled={off || locked}
        onCheckedChange={(checked) => set(checked ? turned : base)}
      />
    );
  }

  if (control === "segmented") {
    return (
      <Segmented
        id={controlId(def)}
        aria-labelledby={labelId(def)}
        options={kind.options}
        value={shown}
        disabled={off || locked}
        onValueChange={set}
      />
    );
  }

  return (
    <Select value={shown ?? ""} disabled={off || locked} onValueChange={set}>
      <SelectTrigger id={controlId(def)}>
        <SelectValue placeholder="Off" />
      </SelectTrigger>
      <SelectContent>
        {kind.options.map((o) => (
          <SelectItem
            key={o.id}
            value={o.id}
            hint={o.id === kind.default ? "default" : undefined}
          >
            {o.label}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}
