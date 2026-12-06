import { useState } from "react";
import { InlineError } from "@/components/callout";
import { Card } from "@/components/card";
import { Input } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import type { FullConfig } from "@/lib/config";
import { useRequestState } from "@/lib/request";
import { APP_FIELDS, type AppField, EDITOR_FIELD } from "@/settings/app-fields";
import { GameDump } from "@/settings/game-dump";
import { ModsList } from "@/settings/mods-list";
import { Row } from "@/settings/row";
import { SettingsSection } from "@/settings/settings-section";
import { PageHeader } from "@/shell/page-header";
import { saveConfig, useConfig } from "@/stores/config";

/** The app's own settings, apart from the randomizer's. Each path field
 * starts again when its path is saved. */
export function AppSettings() {
  const [game] = useConfig.usePath("config.game");
  return (
    <>
      <PageHeader title="Settings" />
      <Card>
        <div className="flex flex-col gap-4 p-4">
          <GameDump key={game} />
          <ModsList />
        </div>
      </Card>
      <GameAssets />
      <UpdateCheck />
      <RandomizerTab />
      <DevTools />
      <EditorCommand />
    </>
  );
}

/** Whether the item tracker draws its icons from the dump. Off until the
 * person turns it on, since zootr-nx ships none of the game's art. Needs a
 * dump, and says so while there's none. */
function GameAssets() {
  const [checked] = useConfig.usePath("config.game_assets");
  const dump = useConfig((s) => s.config.game !== null);
  return (
    <SwitchRow
      field={APP_FIELDS.gameAssets}
      checked={checked}
      change={(on) => ({ game_assets: on })}
      blocked={dump ? undefined : "Set the game dump first"}
    />
  );
}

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

/** A row whose switch saves one app setting, saying why if it can't. */
function SwitchRow({ field, checked, change, blocked }: SwitchRowProps) {
  const save = useRequestState();
  return (
    <SettingsSection>
      <Row {...field} under={<InlineError error={save.error} />}>
        <Tooltip open={blocked ? undefined : false}>
          <TooltipTrigger asChild>
            {/* A disabled switch takes no hover, so its wrapper says why. */}
            <span tabIndex={blocked ? 0 : undefined}>
              <Switch
                id={field.id}
                checked={checked}
                disabled={!!blocked || save.busy}
                onCheckedChange={(on) => save.run(() => saveConfig(change(on)))}
              />
            </span>
          </TooltipTrigger>
          <TooltipContent>{blocked}</TooltipContent>
        </Tooltip>
      </Row>
    </SettingsSection>
  );
}

/** Shows or hides everything only developers need. */
function DevTools() {
  const [checked] = useConfig.usePath("config.dev_tools");
  return (
    <SwitchRow
      field={APP_FIELDS.devTools}
      checked={checked}
      change={(on) => ({ dev_tools: on })}
    />
  );
}

/** The command the map's dev mode opens a logic file with, saved when the
 * field loses focus or on Enter. Shown with developer tools on. */
function EditorCommand() {
  const [devTools] = useConfig.usePath("config.dev_tools");
  const [saved] = useConfig.usePath("config.editor");
  const [draft, setDraft] = useState<string | null>(null);
  const save = useRequestState();
  if (!devTools) return null;
  const commit = () => {
    if (draft === null || draft === saved) return setDraft(null);
    save.run(async () => {
      await saveConfig({ editor: draft.trim() });
      setDraft(null);
    });
  };
  return (
    <SettingsSection>
      <Row {...EDITOR_FIELD} under={<InlineError error={save.error} />}>
        <Input
          id={EDITOR_FIELD.id}
          className="w-64 font-mono text-xs"
          placeholder="code -g {path}:{line}"
          value={draft ?? saved}
          disabled={save.busy}
          onChange={(e) => setDraft(e.target.value)}
          onBlur={commit}
          onKeyDown={(e) => e.key === "Enter" && commit()}
        />
      </Row>
    </SettingsSection>
  );
}

/** Whether the app asks GitHub for a newer release. */
function UpdateCheck() {
  const [off] = useConfig.usePath("config.no_update_check");
  return (
    <SwitchRow
      field={APP_FIELDS.updateCheck}
      checked={!off}
      change={(on) => ({ no_update_check: !on })}
    />
  );
}

/** Whether seeds add the Randomizer tab to the − menu. Saved inverted, so
 * a config without it keeps the tab. */
function RandomizerTab() {
  const [off] = useConfig.usePath("config.no_randomizer_tab");
  return (
    <SwitchRow
      field={APP_FIELDS.randomizerTab}
      checked={!off}
      change={(on) => ({ no_randomizer_tab: !on })}
    />
  );
}
