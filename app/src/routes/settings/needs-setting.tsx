import { Button } from "@/components/ui/button";
import { useBusy } from "@/lib/request";
import { useSaveDraft } from "@/lib/use-save-config";
import { useSettingLabel } from "@/routes/settings/use-setting-label";

/** Props for {@link NeedsSetting}. */
interface NeedsSettingProps {
  /** The toggle that deals the check, or a choice's pick as `id=pick`. */
  setting: string;
}

/** Says the settings don't deal a check, which one does, and turns it on. */
export function NeedsSetting({ setting }: NeedsSettingProps) {
  const label = useSettingLabel();

  return (
    <div className="flex items-center gap-2 text-ink-muted text-xs">
      Your settings don't deal this check. {label(setting)} does
      <TurnOn setting={setting} />
    </div>
  );
}

/** The button that turns the setting on. Subscribes to the request and the
 * setting's label. */
function TurnOn({ setting }: NeedsSettingProps) {
  const label = useSettingLabel();
  const store = useSaveDraft();
  const busy = useBusy();

  const [id = setting, pick = true] = setting.split("=");

  return (
    <Button
      size="sm"
      variant="secondary"
      disabled={busy}
      onClick={() =>
        store((c) => ({ settings: { ...c.settings, [id]: pick } }))
      }
    >
      Turn on {label(setting)}
    </Button>
  );
}
