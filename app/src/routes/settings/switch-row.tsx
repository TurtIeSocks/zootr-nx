import { Row } from "@/components/row";
import { SettingsSection } from "@/components/settings-section";
import { Switch } from "@/components/ui/switch";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import type { AppField } from "@/lib/app-fields";
import type { FullConfig } from "@/lib/config";
import { useRequestState } from "@/lib/request";
import { useScope } from "@/lib/scope";
import { saveDraft } from "@/stores/draft";

/** Props for {@link SwitchRow}. */
interface SwitchRowProps {
  field: AppField;
  checked: boolean;
  /** The config change turning it `on` or off saves. */
  change: (on: boolean) => Partial<FullConfig>;
  /** Why it can't change now, if it can't: the switch is off limits and
   * says so on hover. */
  blocked?: string;
}

/** A row whose switch saves one setting, in the scope around it (the
 * defaults, or the open run's draft), saying why if it can't. */
export function SwitchRow({ field, checked, change, blocked }: SwitchRowProps) {
  return (
    <SettingsSection>
      <Row {...field}>
        <Tooltip open={blocked ? undefined : false}>
          <TooltipTrigger asChild>
            {/* A disabled switch takes no hover, so its wrapper says why. */}
            <span tabIndex={blocked ? 0 : undefined}>
              <SaveSwitch
                field={field}
                checked={checked}
                change={change}
                blocked={blocked}
              />
            </span>
          </TooltipTrigger>
          <TooltipContent>{blocked}</TooltipContent>
        </Tooltip>
      </Row>
    </SettingsSection>
  );
}

/** The switch itself, held off while its save runs. Subscribes to the
 * request and the scope it saves in. */
function SaveSwitch({ field, checked, change, blocked }: SwitchRowProps) {
  const save = useRequestState();
  const scope = useScope();

  return (
    <Switch
      id={field.id}
      checked={checked}
      disabled={!!blocked || save.busy}
      onCheckedChange={(on) => save.run(() => saveDraft(change(on), scope))}
    />
  );
}
