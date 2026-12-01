import { Button } from "@/components/ui/button";
import { useRequest } from "@/lib/request";
import { useSaveConfig } from "@/settings/use-save-config";
import { useSettingLabel } from "@/settings/use-setting-label";

/** Props for {@link NeedsSetting}. */
interface NeedsSettingProps {
  /** The toggle that deals the check. */
  setting: string;
}

/** Says the settings don't deal a check, which one does, and turns it on. */
export function NeedsSetting({ setting }: NeedsSettingProps) {
  const label = useSettingLabel();
  const store = useSaveConfig();
  const { busy } = useRequest();
  return (
    <div className="flex items-center gap-2 text-ink-muted text-xs">
      Your settings don't deal this check. {label(setting)} does
      <Button
        size="sm"
        variant="secondary"
        disabled={busy}
        onClick={() =>
          store((c) => ({ settings: { ...c.settings, [setting]: true } }))
        }
      >
        Turn on {label(setting)}
      </Button>
    </div>
  );
}
